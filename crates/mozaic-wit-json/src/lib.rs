use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::value::RawValue;

macro_rules! decimal_string_int {
    ($name:ident, $inner:ty) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct $name(pub $inner);

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = String::deserialize(deserializer)?;
                if !canonical_integer(&text) {
                    return Err(serde::de::Error::custom(format!(
                        "`{text}` isn't a canonical decimal integer"
                    )));
                }
                text.parse().map($name).map_err(serde::de::Error::custom)
            }
        }
    };
}

fn canonical_integer(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let negative = digits.len() < text.len();
    digits.bytes().all(|byte| byte.is_ascii_digit())
        && match digits {
            "" => false,
            "0" => !negative,
            _ => !digits.starts_with('0'),
        }
}

decimal_string_int!(U64, u64);
decimal_string_int!(S64, i64);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct F32(pub f32);

impl Serialize for F32 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if !self.0.is_finite() {
            return Err(non_finite(self.0));
        }
        serializer.serialize_f32(self.0)
    }
}

impl<'de> Deserialize<'de> for F32 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let narrow = f64::deserialize(deserializer)? as f32;
        if narrow.is_finite() {
            Ok(F32(narrow))
        } else {
            Err(serde::de::Error::custom("number is outside the f32 range"))
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct F64(pub f64);

impl Serialize for F64 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if !self.0.is_finite() {
            return Err(non_finite(self.0));
        }
        serializer.serialize_f64(self.0)
    }
}

impl<'de> Deserialize<'de> for F64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        f64::deserialize(deserializer).map(F64)
    }
}

fn non_finite<E: serde::ser::Error>(value: impl std::fmt::Display) -> E {
    E::custom(format!(
        "{value} has no JSON encoding: WIT floats on the wire are finite"
    ))
}

pub trait Fact: Serialize + DeserializeOwned {
    const TYPE: &'static str;
}

pub trait Live: Serialize + DeserializeOwned {
    const TYPE: &'static str;
}

pub trait Request: Serialize + DeserializeOwned {
    const TYPE: &'static str;
    type Reply: Serialize + DeserializeOwned;
}

pub const REPLY_SUFFIX: &str = "#reply";

pub fn reply_type(request_type: &str) -> String {
    format!("{request_type}{REPLY_SUFFIX}")
}

#[derive(Clone, Debug, PartialEq)]
pub enum Answer<R> {
    Now(R),
    Later(Duration),
}

impl<R: Serialize> Answer<R> {
    pub fn encode(self) -> Result<Answer<String>, String> {
        Ok(match self {
            Answer::Now(reply) => Answer::Now(encode(&reply)?),
            Answer::Later(within) => Answer::Later(within),
        })
    }
}

pub trait Query: Serialize + DeserializeOwned {
    const TYPE: &'static str;
    type Reply: Serialize + DeserializeOwned;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event<P> {
    pub id: String,
    pub seq: u64,
    pub ts: u64,
    pub stream: String,
    pub source: String,
    pub caused_by: Option<String>,
    #[serde(rename = "type")]
    pub type_name: String,
    pub version: String,
    pub payload: P,
}

impl Event<Box<RawValue>> {
    pub fn parse(text: &str) -> Result<Self, String> {
        decode(text)
    }

    pub fn decode<P: DeserializeOwned>(self) -> Result<Event<P>, String> {
        let payload = decode(self.payload.get())
            .map_err(|reason| format!("`{}` payload: {reason}", self.type_name))?;
        Ok(Event {
            id: self.id,
            seq: self.seq,
            ts: self.ts,
            stream: self.stream,
            source: self.source,
            caused_by: self.caused_by,
            type_name: self.type_name,
            version: self.version,
            payload,
        })
    }
}

pub fn decode<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|error| error.to_string())
}

pub fn encode<T: Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string(value).map_err(|error| error.to_string())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bytes(pub Vec<u8>);

impl Serialize for Bytes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for Bytes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        STANDARD
            .decode(text)
            .map(Bytes)
            .map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all = "camelCase")]
pub enum WitResult<T, E> {
    Ok { value: T },
    Err { value: E },
}

impl<T, E> From<Result<T, E>> for WitResult<T, E> {
    fn from(result: Result<T, E>) -> Self {
        match result {
            Ok(value) => WitResult::Ok { value },
            Err(value) => WitResult::Err { value },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_becomes_a_wit_result() {
        assert_eq!(
            serde_json::to_value(WitResult::<u32, String>::from(Ok(1))).unwrap(),
            serde_json::json!({"_tag": "ok", "value": 1})
        );
        assert_eq!(
            serde_json::to_value(WitResult::<u32, String>::from(Err("no".to_owned()))).unwrap(),
            serde_json::json!({"_tag": "err", "value": "no"})
        );
    }

    #[test]
    fn u64_is_a_decimal_string() {
        assert_eq!(
            serde_json::to_string(&U64(u64::MAX)).unwrap(),
            "\"18446744073709551615\""
        );
        assert_eq!(
            serde_json::from_str::<U64>("\"9007199254740993\"").unwrap(),
            U64(9_007_199_254_740_993)
        );
    }

    #[test]
    fn u64_rejects_numbers_overflow_and_negatives() {
        assert!(serde_json::from_str::<U64>("1").is_err());
        assert!(serde_json::from_str::<U64>("\"18446744073709551616\"").is_err());
        assert!(serde_json::from_str::<U64>("\"-1\"").is_err());
    }

    #[test]
    fn s64_keeps_its_extremes() {
        assert_eq!(
            serde_json::to_string(&S64(i64::MIN)).unwrap(),
            "\"-9223372036854775808\""
        );
        assert_eq!(
            serde_json::from_str::<S64>("\"9223372036854775807\"").unwrap(),
            S64(i64::MAX)
        );
    }

    #[test]
    fn f32_writes_shortest_form() {
        assert_eq!(serde_json::to_string(&F32(0.1)).unwrap(), "0.1");
    }

    #[test]
    fn f32_rejects_values_beyond_its_range() {
        assert!(serde_json::from_str::<F32>("1e39").is_err());
    }

    #[test]
    fn f64_round_trips_exactly() {
        let value: f64 = 0.1 + 0.2;
        let text = serde_json::to_string(&value).unwrap();
        assert_eq!(
            serde_json::from_str::<f64>(&text).unwrap().to_bits(),
            value.to_bits()
        );
    }

    #[test]
    fn bytes_are_padded_standard_base64() {
        assert_eq!(
            serde_json::to_string(&Bytes(vec![255, 0, 1])).unwrap(),
            "\"/wAB\""
        );
        assert_eq!(
            serde_json::from_str::<Bytes>("\"AQ==\"").unwrap(),
            Bytes(vec![1])
        );
        assert_eq!(serde_json::to_string(&Bytes::default()).unwrap(), "\"\"");
    }

    #[test]
    fn bytes_reject_non_canonical_base64() {
        for text in ["[1]", "\"AQ\"", "\"AR==\"", "\"_w==\"", "\"AQ==\\n\""] {
            assert!(serde_json::from_str::<Bytes>(text).is_err(), "{text}");
        }
    }

    const ENVELOPE: &str = r#"{"id":"01JC0000000000000000000000","seq":812,"ts":1793893530175,"stream":"session:3","source":"mozaic:blocks","causedBy":null,"type":"mozaic:blocks/block-exited","version":"0.2.0","payload":{"block":"b-7"}}"#;

    #[derive(Debug, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Exited {
        block: String,
    }

    #[test]
    fn an_event_parses_the_envelope_and_decodes_its_payload() {
        let event = Event::parse(ENVELOPE).unwrap();
        assert_eq!(event.type_name, "mozaic:blocks/block-exited");
        let event: Event<Exited> = event.decode().unwrap();
        assert_eq!((event.seq, event.ts), (812, 1_793_893_530_175));
        assert_eq!(event.caused_by, None);
        assert_eq!(
            event.payload,
            Exited {
                block: "b-7".into()
            }
        );
    }

    #[test]
    fn an_event_writes_the_envelope_it_reads() {
        let event: Event<serde_json::Value> = serde_json::from_str(ENVELOPE).unwrap();
        assert_eq!(serde_json::to_string(&event).unwrap(), ENVELOPE);
    }

    #[test]
    fn an_event_names_its_type_when_the_payload_is_wrong() {
        let wrong = ENVELOPE.replace(r#"{"block":"b-7"}"#, r#"{"block":7}"#);
        let error = Event::parse(&wrong)
            .unwrap()
            .decode::<Exited>()
            .unwrap_err();
        assert!(
            error.starts_with("`mozaic:blocks/block-exited` payload: invalid type: integer `7`"),
            "{error}"
        );
    }

    #[test]
    fn an_envelope_with_an_unknown_key_is_read() {
        let extra = ENVELOPE.replace(r#""seq":812"#, r#""seq":812,"extra":1"#);
        assert_eq!(Event::parse(&extra).unwrap().seq, 812);
    }

    #[test]
    fn a_result_with_an_unknown_key_is_read() {
        assert_eq!(
            serde_json::from_str::<WitResult<u32, String>>(r#"{"_tag":"ok","value":1,"extra":1}"#)
                .unwrap(),
            WitResult::Ok { value: 1 }
        );
    }

    #[test]
    fn result_is_tagged() {
        let ok: WitResult<(), String> = WitResult::Ok { value: () };
        assert_eq!(
            serde_json::to_string(&ok).unwrap(),
            r#"{"_tag":"ok","value":null}"#
        );
        let err: WitResult<(), String> = WitResult::Err {
            value: "nope".into(),
        };
        assert_eq!(
            serde_json::to_string(&err).unwrap(),
            r#"{"_tag":"err","value":"nope"}"#
        );
    }
}
