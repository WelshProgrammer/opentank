//! Fixed-size records, as the tables of the pack and of a level hold them back to back.

use std::convert::Infallible;
use std::marker::PhantomData;

use crate::bytes::WrongSize;
use crate::fixed::Fixed;
use crate::parse::Parse;

mod sealed {
    pub trait Sealed {}
    impl<const N: usize> Sealed for [u8; N] {}
}

/// The bytes of one record: an array of a fixed length.
pub trait RecordBytes: sealed::Sealed + Sized {
    /// The length of the array.
    const LEN: usize;

    /// `data` as whole records, and the bytes left over after the last whole one.
    fn split(data: &[u8]) -> (&[Self], &[u8]);
}

impl<const N: usize> RecordBytes for [u8; N] {
    const LEN: usize = N;

    fn split(data: &[u8]) -> (&[Self], &[u8]) {
        data.as_chunks::<N>()
    }
}

/// A record of a fixed size.
pub trait Record: Sized {
    /// What a table of these records is called in an error.
    const NAME: &'static str;

    /// The record's bytes.
    type Bytes: RecordBytes;

    /// What can be wrong with a record's values. [`Infallible`] when every bit pattern is a
    /// record.
    type Error;

    /// Reads one record.
    ///
    /// # Errors
    ///
    /// `Self::Error` when a field holds a value outside its set.
    fn read(bytes: &Self::Bytes) -> Result<Self, Self::Error>;
}

/// The size of one `R` in bytes.
#[must_use]
pub const fn size_of<R: Record>() -> usize {
    <R::Bytes as RecordBytes>::LEN
}

/// `data` as exactly `count` records of `R`.
///
/// # Errors
///
/// [`WrongSize`] when `data` is any other length.
pub fn split<R: Record>(data: &[u8], count: usize) -> Result<&[R::Bytes], WrongSize> {
    let (records, rest) = R::Bytes::split(data);
    if records.len() == count && rest.is_empty() {
        Ok(records)
    } else {
        Err(WrongSize {
            what: R::NAME,
            expected: count.saturating_mul(size_of::<R>()),
            actual: data.len(),
        })
    }
}

/// `data` as records of `R`, however many there are, or `None` when it ends part way through
/// one.
#[must_use]
pub fn split_whole<R: Record>(data: &[u8]) -> Option<&[R::Bytes]> {
    let (records, rest) = R::Bytes::split(data);
    rest.is_empty().then_some(records)
}

/// Reads one record no value of which can be wrong.
#[must_use]
pub fn read<R: Record<Error = Infallible>>(bytes: &R::Bytes) -> R {
    match R::read(bytes) {
        Ok(record) => record,
        Err(never) => match never {},
    }
}

/// Reads every record of `records`, for a record no value of which can be wrong.
#[must_use]
pub fn read_all<R: Record<Error = Infallible>>(records: &[R::Bytes]) -> Vec<R> {
    records.iter().map(read).collect()
}

/// Reads every record of `records`.
///
/// # Errors
///
/// The position of the first record with a bad value, and what is wrong with it.
pub fn try_read_all<R: Record>(records: &[R::Bytes]) -> Result<Vec<R>, (usize, R::Error)> {
    records
        .iter()
        .enumerate()
        .map(|(index, bytes)| R::read(bytes).map_err(|error| (index, error)))
        .collect()
}

/// Little-endian fields at fixed offsets of a record. An offset that would reach past the end
/// of the record does not compile.
pub(crate) trait Fields {
    fn bytes_at<const AT: usize, const LEN: usize>(&self) -> [u8; LEN];

    fn u8_at<const AT: usize>(&self) -> u8 {
        let [byte] = self.bytes_at::<AT, 1>();
        byte
    }

    fn u16_at<const AT: usize>(&self) -> u16 {
        u16::from_le_bytes(self.bytes_at::<AT, 2>())
    }

    fn i16_at<const AT: usize>(&self) -> i16 {
        i16::from_le_bytes(self.bytes_at::<AT, 2>())
    }

    fn u32_at<const AT: usize>(&self) -> u32 {
        u32::from_le_bytes(self.bytes_at::<AT, 4>())
    }

    fn fixed_at<const AT: usize>(&self) -> Fixed {
        Fixed::from_le_bytes(self.bytes_at::<AT, 4>())
    }
}

impl<const N: usize> Fields for [u8; N] {
    fn bytes_at<const AT: usize, const LEN: usize>(&self) -> [u8; LEN] {
        const { assert!(AT + LEN <= N, "the field reaches past the end of the record") };
        let mut field = [0; LEN];
        for (to, from) in field.iter_mut().zip(self.iter().skip(AT)) {
            *to = *from;
        }
        field
    }
}

/// What indexes a table: a number with a fixed range.
pub trait Key: Copy {
    /// How many values the key takes, which is how many records its tables hold.
    const COUNT: usize;

    /// The key's position in a table.
    fn index(self) -> usize;
}

/// A table of `K::COUNT` records of `R`, indexed by `K`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Table<K, R> {
    records: Vec<R>,
    key: PhantomData<fn(K)>,
}

impl<K: Key, R> Table<K, R> {
    /// The record of `key`.
    #[must_use]
    pub fn get(&self, key: K) -> &R {
        &self.records[key.index()]
    }

    /// Every record, in table order.
    #[must_use]
    pub fn records(&self) -> &[R] {
        &self.records
    }
}

impl<K: Key, R: Record<Error = Infallible>> Parse<'_> for Table<K, R> {
    type Error = WrongSize;

    fn parse(bytes: &[u8]) -> Result<Self, WrongSize> {
        Ok(Self {
            records: read_all(split::<R>(bytes, K::COUNT)?),
            key: PhantomData,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Eq)]
    struct Pair(u16, u8);

    impl Record for Pair {
        const NAME: &'static str = "pair table";
        type Bytes = [u8; 4];
        type Error = Infallible;

        fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
            Ok(Self(bytes.u16_at::<0>(), bytes.u8_at::<3>()))
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Third(u8);

    impl Key for Third {
        const COUNT: usize = 3;

        fn index(self) -> usize {
            usize::from(self.0)
        }
    }

    #[test]
    fn a_table_is_its_key_count_of_records() {
        let data = [1, 0, 9, 7, 2, 1, 9, 8, 255, 255, 9, 9];
        let table = Table::<Third, Pair>::parse(&data).unwrap();
        assert_eq!(table.records(), [Pair(1, 7), Pair(258, 8), Pair(65_535, 9)]);
        assert_eq!(table.get(Third(1)), &Pair(258, 8));
        let wrong = |actual| WrongSize {
            what: "pair table",
            expected: 12,
            actual,
        };
        assert_eq!(Table::<Third, Pair>::parse(&data[..11]), Err(wrong(11)));
        assert_eq!(Table::<Third, Pair>::parse(&data[..8]), Err(wrong(8)));
        assert_eq!(Table::<Third, Pair>::parse(&[0; 16]), Err(wrong(16)));
    }

    #[test]
    fn fields_read_little_endian_at_their_offsets() {
        let record = [1, 2, 3, 4, 255, 255, 0, 128];
        assert_eq!(record.u8_at::<7>(), 128);
        assert_eq!(record.u16_at::<1>(), 770);
        assert_eq!(record.i16_at::<4>(), -1);
        assert_eq!(record.u32_at::<0>(), 67_305_985);
        assert_eq!(record.fixed_at::<4>(), Fixed(i32::MIN + 65_535));
        assert_eq!(record.bytes_at::<5, 3>(), [255, 0, 128]);
        assert_eq!(size_of::<Pair>(), 4);
    }
}
