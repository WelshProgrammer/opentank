//! Raw numbers from the data files, and the closed sets and ranges they name.

/// A raw value that names no member of a closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{what} {value} does not exist")]
pub struct Unknown {
    /// What the value should have named.
    pub what: &'static str,
    /// The value.
    pub value: u32,
}

/// A number past the end of the range it should lie in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{what} {value} does not exist; there are {count}, numbered from 0")]
pub struct OutOfRange {
    /// What the number should have named.
    pub what: &'static str,
    /// The number.
    pub value: u32,
    /// How many there are.
    pub count: usize,
}

/// Declares an enum over a closed set of raw values, with `ALL`, `raw` and a `TryFrom` that
/// gives [`Unknown`] for any other value.
#[macro_export]
macro_rules! raw_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident($int:ident) as $what:literal {
            $($(#[$variant_meta:meta])* $variant:ident = $value:literal,)+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr($int)]
        $vis enum $name {
            $($(#[$variant_meta])* $variant = $value,)+
        }

        impl $name {
            /// Every member, in order of the raw values.
            #[allow(dead_code, reason = "a private set need not use every item declared here")]
            pub const ALL: [Self; [$($value),+].len()] = [$(Self::$variant),+];

            /// The raw value.
            #[must_use]
            #[allow(dead_code, reason = "a private set need not use every item declared here")]
            pub const fn raw(self) -> $int {
                self as $int
            }
        }

        impl TryFrom<$int> for $name {
            type Error = $crate::raw::Unknown;

            fn try_from(value: $int) -> Result<Self, Self::Error> {
                match value {
                    $($value => Ok(Self::$variant),)+
                    _ => Err($crate::raw::Unknown {
                        what: $what,
                        value: u32::from(value),
                    }),
                }
            }
        }
    };
}

/// Declares a number with a range from 0 to one less than a count, with `COUNT`, `get`, `all`,
/// a `TryFrom` that gives [`OutOfRange`] past the end, [`Key`](crate::record::Key) so it can
/// index a table, and `Serialize` and `Deserialize` as the bare integer, where a number past the
/// end fails to decode.
#[macro_export]
macro_rules! number {
    ($(#[$meta:meta])* $vis:vis struct $name:ident($int:ty), $count:expr, $what:literal) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        $vis struct $name($int);

        impl $name {
            /// How many there are.
            pub const COUNT: usize = $count;

            /// The lowest number.
            pub const FIRST: Self = Self(0);

            /// The number `value`, or `None` past the end.
            #[must_use]
            pub const fn new(value: $int) -> Option<Self> {
                if (value as usize) < Self::COUNT {
                    Some(Self(value))
                } else {
                    None
                }
            }

            /// The number itself.
            #[must_use]
            pub const fn get(self) -> $int {
                self.0
            }

            /// Every number, lowest first.
            pub fn all() -> impl Iterator<Item = Self> {
                (0..Self::COUNT).filter_map(|number| <$int>::try_from(number).ok()).map(Self)
            }
        }

        impl TryFrom<$int> for $name {
            type Error = $crate::raw::OutOfRange;

            fn try_from(value: $int) -> Result<Self, Self::Error> {
                if usize::from(value) < Self::COUNT {
                    Ok(Self(value))
                } else {
                    Err($crate::raw::OutOfRange {
                        what: $what,
                        value: u32::from(value),
                        count: Self::COUNT,
                    })
                }
            }
        }

        impl $crate::raw::serde::Serialize for $name {
            fn serialize<S: $crate::raw::serde::Serializer>(
                &self,
                serializer: S,
            ) -> Result<S::Ok, S::Error> {
                serializer.serialize_newtype_struct(stringify!($name), &self.0)
            }
        }

        impl<'de> $crate::raw::serde::Deserialize<'de> for $name {
            fn deserialize<D: $crate::raw::serde::Deserializer<'de>>(
                deserializer: D,
            ) -> Result<Self, D::Error> {
                struct Visitor;

                impl<'de> $crate::raw::serde::de::Visitor<'de> for Visitor {
                    type Value = $name;

                    fn expecting(
                        &self,
                        formatter: &mut ::core::fmt::Formatter<'_>,
                    ) -> ::core::fmt::Result {
                        formatter.write_str($what)
                    }

                    fn visit_newtype_struct<D: $crate::raw::serde::Deserializer<'de>>(
                        self,
                        deserializer: D,
                    ) -> Result<$name, D::Error> {
                        let value =
                            <$int as $crate::raw::serde::Deserialize>::deserialize(deserializer)?;
                        $name::try_from(value).map_err($crate::raw::serde::de::Error::custom)
                    }
                }

                deserializer.deserialize_newtype_struct(stringify!($name), Visitor)
            }
        }

        impl $crate::record::Key for $name {
            const COUNT: usize = $count;

            fn index(self) -> usize {
                usize::from(self.0)
            }
        }
    };
}

pub use {number, raw_enum};

#[doc(hidden)]
pub use serde;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::Key;

    raw_enum! {
        /// A sample set.
        #[derive(serde::Serialize, serde::Deserialize)]
        enum Sample(u8) as "sample" {
            /// The first.
            First = 2,
            /// The second.
            Second = 5,
        }
    }

    number! {
        /// A sample number.
        struct Small(u8), 3, "small number"
    }

    number! {
        /// A sample number wider than a byte.
        struct Wide(u16), 300, "wide number"
    }

    #[test]
    fn an_enum_takes_only_its_own_raw_values() {
        assert_eq!(Sample::ALL, [Sample::First, Sample::Second]);
        assert_eq!(Sample::try_from(5), Ok(Sample::Second));
        assert_eq!(Sample::Second.raw(), 5);
        let error = Sample::try_from(3).unwrap_err();
        assert_eq!(
            error,
            Unknown {
                what: "sample",
                value: 3
            }
        );
        assert_eq!(error.to_string(), "sample 3 does not exist");
    }

    #[test]
    fn a_number_stops_at_its_count() {
        assert_eq!(Small::try_from(2).map(Small::get), Ok(2));
        assert_eq!(Small::try_from(2).map(Key::index), Ok(2));
        assert_eq!(Small::all().count(), 3);
        assert_eq!(Small::all().next(), Some(Small::FIRST));
        assert_eq!(Small::new(2), Small::try_from(2).ok());
        assert_eq!(Small::new(3), None);
        let error = Small::try_from(3).unwrap_err();
        assert_eq!(
            error.to_string(),
            "small number 3 does not exist; there are 3, numbered from 0"
        );
    }

    #[test]
    fn a_number_decodes_only_within_its_count_and_keeps_its_bytes() {
        let two = postcard::to_stdvec(&Small::try_from(2).unwrap()).unwrap();
        assert_eq!(two, [2]);
        assert_eq!(postcard::from_bytes::<Small>(&two), Ok(Small::new(2).unwrap()));
        assert!(postcard::from_bytes::<Small>(&[3]).is_err());
        assert!(postcard::from_bytes::<Small>(&[255]).is_err());

        let wide = Wide::all().last().unwrap();
        assert_eq!(wide.get(), 299);
        assert_eq!(Wide::new(300), None);
        assert_eq!(Wide::FIRST.get(), 0);
        let bytes = postcard::to_stdvec(&wide).unwrap();
        assert_eq!(bytes, [0xAB, 0x02]);
        assert_eq!(postcard::from_bytes::<Wide>(&bytes), Ok(wide));
        assert!(postcard::from_bytes::<Wide>(&[0xAC, 0x02]).is_err());
    }

    #[test]
    fn an_enum_decodes_only_its_own_members_and_keeps_its_bytes() {
        let bytes = postcard::to_stdvec(&Sample::Second).unwrap();
        assert_eq!(bytes, [1]);
        assert_eq!(postcard::from_bytes::<Sample>(&bytes), Ok(Sample::Second));
        assert!(postcard::from_bytes::<Sample>(&[2]).is_err());
    }
}
