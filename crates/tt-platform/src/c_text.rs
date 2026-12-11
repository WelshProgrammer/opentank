//! C strings that SDL hands back, read up to a limit.

use std::ffi::c_char;

/// What [`read_c_text`] found behind a pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CText {
    /// The pointer was null.
    Null,
    /// The bytes before the NUL, which came within the limit.
    Whole(Vec<u8>),
    /// The limit's worth of bytes, none of them a NUL.
    Cut(Vec<u8>),
}

impl CText {
    /// The text when the NUL came within the limit, with bytes outside UTF-8 replaced by
    /// U+FFFD.
    pub(crate) fn whole(&self) -> Option<String> {
        match self {
            Self::Whole(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
            Self::Null | Self::Cut(_) => None,
        }
    }

    /// The text read, whole or cut at the limit, with bytes outside UTF-8 replaced by U+FFFD:
    /// a character cut part way becomes one U+FFFD. Empty for a null pointer.
    pub(crate) fn lossy(&self) -> String {
        match self {
            Self::Null => String::new(),
            Self::Whole(bytes) | Self::Cut(bytes) => String::from_utf8_lossy(bytes).into_owned(),
        }
    }
}

/// Copies the C string at `text` a byte at a time, stopping at its NUL or after `limit`
/// bytes, whichever comes first. The NUL counts towards the limit, so a NUL in byte `limit`
/// gives [`CText::Whole`] and none in the first `limit` bytes gives [`CText::Cut`] of exactly
/// `limit` bytes. No byte after the NUL or past the limit is read, and the result owns its
/// bytes, so SDL may reuse its buffer at once.
///
/// # Safety
///
/// `text` is null, or points at bytes that can be read up to and including a NUL or up to
/// `limit` bytes, whichever comes first, and nothing writes them during the call.
pub(crate) unsafe fn read_c_text(text: *const c_char, limit: usize) -> CText {
    if text.is_null() {
        return CText::Null;
    }
    let start = text.cast::<u8>();
    let mut bytes = Vec::new();
    for offset in 0..limit {
        // SAFETY: no NUL came before `offset` and it is below the limit, so the caller
        // vouches for this byte.
        let byte = unsafe { start.add(offset).read() };
        if byte == 0 {
            return CText::Whole(bytes);
        }
        bytes.push(byte);
    }
    CText::Cut(bytes)
}

#[cfg(test)]
mod tests;
