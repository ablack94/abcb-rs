use std::fmt;
use std::str::FromStr;

use rust_decimal::Decimal;
use serde::{de, Deserialize, Deserializer, Serialize, Serializer};

/// Decimal newtype that round-trips through string serialization.
///
/// Coinbase (and most exchanges) send numeric fields as JSON strings to avoid
/// floating-point precision loss. The deserializer accepts strings, integers,
/// and floats; the serializer always emits a string.
macro_rules! decimal_newtype {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub Decimal);

        impl $name {
            pub const ZERO: Self = Self(Decimal::ZERO);

            pub fn new(value: Decimal) -> Self {
                Self(value)
            }

            pub fn into_inner(self) -> Decimal {
                self.0
            }
        }

        impl From<Decimal> for $name {
            fn from(d: Decimal) -> Self {
                Self(d)
            }
        }

        impl From<$name> for Decimal {
            fn from(v: $name) -> Self {
                v.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }

        impl FromStr for $name {
            type Err = rust_decimal::Error;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Decimal::from_str(s).map(Self)
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                deserialize_decimal(d).map(Self)
            }
        }
    };
}

decimal_newtype!(Price, "A price quoted in the quote currency.");
decimal_newtype!(Size, "A quantity in the base currency (order/trade size, volume).");
decimal_newtype!(
    Amount,
    "A currency amount — used for balances, fees, totals, and other quote-side values."
);

fn deserialize_decimal<'de, D: Deserializer<'de>>(d: D) -> Result<Decimal, D::Error> {
    struct V;
    impl<'de> de::Visitor<'de> for V {
        type Value = Decimal;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a decimal number or numeric string")
        }

        fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
            if v.is_empty() {
                return Ok(Decimal::ZERO);
            }
            Decimal::from_str(v).map_err(E::custom)
        }

        fn visit_borrowed_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
            self.visit_str(v)
        }

        fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
            self.visit_str(&v)
        }

        fn visit_f64<E: de::Error>(self, v: f64) -> Result<Self::Value, E> {
            Decimal::try_from(v).map_err(E::custom)
        }

        fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
            Ok(Decimal::from(v))
        }

        fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
            Ok(Decimal::from(v))
        }
    }
    d.deserialize_any(V)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserialize_from_string() {
        let p: Price = serde_json::from_str("\"50000.50\"").unwrap();
        assert_eq!(p.0, Decimal::from_str("50000.50").unwrap());
    }

    #[test]
    fn deserialize_from_number() {
        let p: Price = serde_json::from_str("50000").unwrap();
        assert_eq!(p.0, Decimal::from(50000));
    }

    #[test]
    fn deserialize_empty_string_is_zero() {
        let p: Price = serde_json::from_str("\"\"").unwrap();
        assert_eq!(p, Price::ZERO);
    }

    #[test]
    fn serialize_emits_string() {
        let p = Price(Decimal::from_str("123.45").unwrap());
        assert_eq!(serde_json::to_string(&p).unwrap(), "\"123.45\"");
    }
}
