use std::collections::HashMap;

use serde::Serialize;
use serde::de::DeserializeOwned;

pub mod testing;

#[cfg(target_arch = "wasm32")]
pub mod bindings {
    wit_bindgen::generate!({
        world: "fold",
        path: "../../wit/fold.wit",
        pub_export_macro: true,
        export_macro_name: "export_world",
        default_bindings_module: "mozaic_fold::bindings",
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub mod bindings {
    wit_bindgen::generate!({
        world: "fold",
        path: "../../wit/fold.wit",
        pub_export_macro: true,
        export_macro_name: "export_world",
        default_bindings_module: "mozaic_fold::bindings",
        export_prefix: "mozaic_fold_",
    });
}

pub struct Streams<F> {
    streams: HashMap<String, F>,
}

impl<F> Default for Streams<F> {
    fn default() -> Self {
        Streams {
            streams: HashMap::new(),
        }
    }
}

impl<F: Default + Serialize + DeserializeOwned> Streams<F> {
    pub fn apply(
        &mut self,
        stream: String,
        apply: impl FnOnce(&mut F) -> Result<(), String>,
    ) -> Result<(), String> {
        apply(self.streams.entry(stream).or_default())
    }

    pub fn read<T>(&self, stream: &str, read: impl FnOnce(&F) -> T) -> T {
        match self.streams.get(stream) {
            Some(state) => read(state),
            None => read(&F::default()),
        }
    }

    pub fn snapshot(&self, stream: &str) -> Result<Vec<u8>, String> {
        self.read(stream, |state| {
            serde_json::to_vec(state).map_err(|error| error.to_string())
        })
    }

    pub fn restore(&mut self, stream: String, state: &[u8]) -> Result<(), String> {
        let state = serde_json::from_slice(state)
            .map_err(|error| format!("restoring `{stream}`: {error}"))?;
        self.streams.insert(stream, state);
        Ok(())
    }

    pub fn close(&mut self, stream: &str) {
        self.streams.remove(stream);
    }
}

#[macro_export]
macro_rules! fold {
    ($state:ty, $($package:ident)::+) => {
        struct MozaicFold;

        thread_local! {
            static STREAMS: ::core::cell::RefCell<$crate::Streams<$state>> =
                ::core::cell::RefCell::default();
        }

        impl $crate::bindings::Guest for MozaicFold {
            fn apply(stream: String, event: String) -> Result<(), String> {
                STREAMS.with_borrow_mut(|streams| {
                    streams.apply(stream, |state| $($package)::+::apply(state, &event))
                })
            }

            fn query(stream: String, name: String, args: String) -> Result<String, String> {
                STREAMS.with_borrow(|streams| {
                    streams.read(&stream, |state| $($package)::+::query(state, &name, &args))
                })
            }

            fn snapshot(stream: String) -> Result<Vec<u8>, String> {
                STREAMS.with_borrow(|streams| streams.snapshot(&stream))
            }

            fn restore(stream: String, state: Vec<u8>) -> Result<(), String> {
                STREAMS.with_borrow_mut(|streams| streams.restore(stream, &state))
            }

            fn close(stream: String) {
                STREAMS.with_borrow_mut(|streams| streams.close(&stream))
            }

            fn upcast(type_name: String, version: String, payload: String) -> Result<String, String> {
                $($package)::+::upcast::<$state>(&type_name, &version, payload)
                    .map_err(|error| error.to_string())
            }
        }

        $crate::bindings::export_world!(MozaicFold with_types_in $crate::bindings);
    };
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    struct Count(u32);

    fn counted(streams: &mut Streams<Count>, stream: &str, times: u32) {
        for _ in 0..times {
            streams
                .apply(stream.into(), |count| {
                    count.0 += 1;
                    Ok(())
                })
                .unwrap();
        }
    }

    #[test]
    fn each_stream_keeps_its_own_state() {
        let mut streams = Streams::default();
        counted(&mut streams, "a", 2);
        counted(&mut streams, "b", 5);
        assert_eq!(streams.read("a", |count| count.0), 2);
        assert_eq!(streams.read("b", |count| count.0), 5);
    }

    #[test]
    fn a_stream_with_no_events_reads_as_the_default() {
        let streams = Streams::<Count>::default();
        assert_eq!(streams.read("never", |count| count.0), 0);
        assert_eq!(streams.snapshot("never").unwrap(), b"0");
    }

    #[test]
    fn a_restored_snapshot_continues_where_it_left_off() {
        let mut streams = Streams::default();
        counted(&mut streams, "a", 3);
        let snapshot = streams.snapshot("a").unwrap();
        let mut restored = Streams::default();
        restored.restore("a".into(), &snapshot).unwrap();
        counted(&mut restored, "a", 1);
        assert_eq!(restored.read("a", |count| count.0), 4);
    }

    #[test]
    fn a_bad_snapshot_names_its_stream() {
        let mut streams = Streams::<Count>::default();
        let error = streams.restore("a".into(), b"{").unwrap_err();
        assert!(error.starts_with("restoring `a`: "), "{error}");
    }

    #[test]
    fn closing_a_stream_drops_its_state() {
        let mut streams = Streams::default();
        counted(&mut streams, "a", 3);
        streams.close("a");
        assert_eq!(streams.read("a", |count| count.0), 0);
    }

    #[test]
    fn an_apply_error_comes_back() {
        let mut streams = Streams::<Count>::default();
        let error = streams.apply("a".into(), |_| Err("no".into()));
        assert_eq!(error, Err("no".into()));
    }
}
