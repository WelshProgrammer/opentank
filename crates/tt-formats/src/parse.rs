//! The shape every format read from one run of bytes shares.

/// A format parsed from bytes it may borrow.
pub trait Parse<'a>: Sized {
    /// Why the bytes are not this format.
    type Error;

    /// Parses `bytes`, which must be the whole of the item and nothing more.
    ///
    /// # Errors
    ///
    /// `Self::Error` when `bytes` is malformed.
    fn parse(bytes: &'a [u8]) -> Result<Self, Self::Error>;
}
