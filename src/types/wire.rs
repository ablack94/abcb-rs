//! Coinbase wire-format helpers used by the types in this module.
//!
//! These exist to handle exchange-specific quirks at the deserialization
//! boundary so the public types stay clean.

use std::fmt;

use chrono::{DateTime, Utc};
use serde::{de, Deserializer};

/// Parse an optional RFC 3339 timestamp where empty strings deserialize to `None`.
///
/// Coinbase sometimes uses `""` to mean "not set" rather than omitting the
/// field or sending `null`. Apply with
/// `#[serde(default, deserialize_with = "deserialize_optional")]`.
pub(crate) fn deserialize_optional<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<DateTime<Utc>>, D::Error> {
    struct V;
    impl<'de> de::Visitor<'de> for V {
        type Value = Option<DateTime<Utc>>;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("an RFC 3339 timestamp, empty string, or null")
        }

        fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
            d.deserialize_any(self)
        }

        fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
            if v.is_empty() {
                Ok(None)
            } else {
                DateTime::parse_from_rfc3339(v)
                    .map(|dt| Some(dt.with_timezone(&Utc)))
                    .map_err(E::custom)
            }
        }

        fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
            self.visit_str(&v)
        }
    }
    d.deserialize_any(V)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Wrap {
        #[serde(default, deserialize_with = "deserialize_optional")]
        t: Option<DateTime<Utc>>,
    }

    #[test]
    fn optional_empty_is_none() {
        let w: Wrap = serde_json::from_str("{\"t\": \"\"}").unwrap();
        assert!(w.t.is_none());
    }

    #[test]
    fn optional_missing_is_none() {
        let w: Wrap = serde_json::from_str("{}").unwrap();
        assert!(w.t.is_none());
    }

    #[test]
    fn optional_valid_rfc3339() {
        let w: Wrap = serde_json::from_str("{\"t\": \"2024-01-01T00:00:00Z\"}").unwrap();
        assert_eq!(w.t.unwrap().to_rfc3339(), "2024-01-01T00:00:00+00:00");
    }
}
