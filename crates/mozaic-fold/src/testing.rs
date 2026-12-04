use serde_json::{Value, json};

type Apply<F> = fn(&mut F, &str) -> Result<(), String>;
type Upcast = fn(&str, &str, String) -> serde_json::Result<String>;
type Query<F> = fn(&F, &str, &str) -> Result<String, String>;

pub struct Folded<F> {
    pub state: F,
    package: &'static str,
    version: &'static str,
    stream: String,
    seq: u64,
    apply: Apply<F>,
    upcast: Upcast,
    query: Query<F>,
}

impl<F: Default> Folded<F> {
    #[doc(hidden)]
    pub fn new(
        package: &'static str,
        versions: &'static [&'static str],
        apply: Apply<F>,
        upcast: Upcast,
        query: Query<F>,
    ) -> Self {
        Folded {
            state: F::default(),
            package,
            version: versions.last().copied().unwrap_or("0.0.0"),
            stream: package.to_owned(),
            seq: 0,
            apply,
            upcast,
            query,
        }
    }

    pub fn on(mut self, stream: &str) -> Self {
        self.stream = stream.to_owned();
        self
    }

    pub fn fold(&mut self, name: &str, payload: Value) -> u64 {
        self.fold_at(name, self.version, payload)
    }

    pub fn fold_at(&mut self, name: &str, version: &str, payload: Value) -> u64 {
        self.try_fold_at(name, version, payload)
            .unwrap_or_else(|error| panic!("folding `{name}`: {error}"));
        self.seq
    }

    pub fn try_fold(&mut self, name: &str, payload: Value) -> Result<(), String> {
        self.try_fold_at(name, self.version, payload)
    }

    pub fn try_fold_at(&mut self, name: &str, version: &str, payload: Value) -> Result<(), String> {
        self.seq += 1;
        let type_name = format!("{}/{name}", self.package);
        let upcast = (self.upcast)(&type_name, version, payload.to_string())
            .map_err(|error| error.to_string())?;
        let payload: Value = serde_json::from_str(&upcast).map_err(|error| error.to_string())?;
        let envelope = json!({
            "id": format!("{:026}", self.seq),
            "seq": self.seq,
            "ts": 1_700_000_000_000_u64 + self.seq,
            "stream": self.stream,
            "source": self.package,
            "causedBy": null,
            "type": type_name,
            "version": self.version,
            "payload": payload,
        });
        (self.apply)(&mut self.state, &envelope.to_string())
    }

    pub fn ask(&self, name: &str, args: Value) -> Value {
        let type_name = format!("{}/{name}", self.package);
        let answer = (self.query)(&self.state, &type_name, &args.to_string())
            .unwrap_or_else(|error| panic!("asking `{name}`: {error}"));
        serde_json::from_str(&answer).unwrap_or_else(|error| panic!("reading `{name}`: {error}"))
    }
}

#[macro_export]
macro_rules! folded {
    ($state:ty, $($package:ident)::+) => {
        $crate::testing::Folded::<$state>::new(
            $($package)::+::PACKAGE,
            $($package)::+::VERSIONS,
            $($package)::+::apply::<$state>,
            $($package)::+::upcast::<$state>,
            $($package)::+::query::<$state>,
        )
    };
}
