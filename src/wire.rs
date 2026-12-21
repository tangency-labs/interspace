//! Strict JSON binding. Deserialize directly from bytes so duplicate keys,
//! including escaped equivalents, cannot be lost by a JSON value map.
use serde::de::{self, MapAccess, SeqAccess, Visitor, value::MapAccessDeserializer};
use serde::{Deserialize, Deserializer, Serialize};
use std::{fmt, marker::PhantomData};

// Derived struct visitors also accept positional arrays. Force every
// schema object through a map visitor, then require its named fields.
#[derive(Deserialize)]
pub(super) struct Object<T>(
    #[serde(
        deserialize_with = "object",
        bound(deserialize = "T: Deserialize<'de>")
    )]
    pub T,
);

fn object<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
    struct Record<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Record<T> {
        type Value = T;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a JSON object")
        }
        fn visit_map<M: MapAccess<'de>>(self, m: M) -> Result<T, M::Error> {
            T::deserialize(MapAccessDeserializer::new(m))
        }
    }
    d.deserialize_map(Record(PhantomData))
}

// Limit list allocation during decoding, before semantic validation.
pub(super) struct Records<T, const MAX: usize>(pub Vec<T>);
impl<'de, T: Deserialize<'de>, const MAX: usize> Deserialize<'de> for Records<T, MAX> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct List<T, const N: usize>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>, const N: usize> Visitor<'de> for List<T, N> {
            type Value = Records<T, N>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "an array of at most {N} objects")
            }
            fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<Self::Value, S::Error> {
                let mut items = Vec::new();
                while let Some(Object(item)) = seq.next_element()? {
                    if items.len() == N {
                        return Err(de::Error::invalid_length(N + 1, &self));
                    }
                    items.push(item);
                }
                Ok(Records(items))
            }
        }
        d.deserialize_seq(List(PhantomData))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub id: String,
    pub revision: String,
    pub sha256: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Measurement {
    pub id: String,
    pub lower: String,
    pub upper: String,
    pub level: String,
    pub method: String,
    #[serde(deserialize_with = "object")]
    pub source: Reference,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Evidence {
    pub format: String,
    pub contract: Object<Reference>,
    pub candidate: Object<Reference>,
    pub measurements: Records<Measurement, 4096>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Frame {
    pub origin: [String; 3],
    pub x: [String; 3],
    pub y: [String; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Profile {
    pub id: String,
    pub kind: String,
    pub frame: Object<Frame>,
    pub radius: String,
    pub tolerance: String,
    pub continuity: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Volume {
    pub id: String,
    pub lo: [String; 3],
    pub hi: [String; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Exclusion {
    pub volume: Object<Volume>,
    pub clearance: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Contract {
    pub format: String,
    pub id: String,
    pub revision: String,
    pub unit: String,
    pub frame: Object<Frame>,
    pub profiles: Records<Profile, 1024>,
    pub permitted: Records<Volume, 1024>,
    pub excluded: Records<Exclusion, 1024>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_named_fields_even_in_lists() {
        type List = Records<Reference, 1>;
        let entry = r#"{"id":"x","revision":"y","sha256":"z"}"#;
        assert!(serde_json::from_str::<List>(&format!("[{entry}]")).is_ok());
        assert!(serde_json::from_str::<List>(&format!("[{entry},{entry}]")).is_err());
        assert!(serde_json::from_str::<List>(r#"[["x","y","z"]]"#).is_err());
        assert!(serde_json::from_str::<Object<Reference>>(r#"["x","y","z"]"#).is_err());
    }
}
