use std::ffi::c_char;

use super::{CText, read_c_text};

/// Reads `bytes` from a heap allocation of exactly their length, so a read past the end
/// touches memory outside it.
fn read(bytes: &[u8], limit: usize) -> CText {
    let exact: Box<[u8]> = Box::from(bytes);
    assert_eq!(exact.len(), bytes.len());
    // SAFETY: the allocation holds `bytes`, which the tests give a NUL or at least `limit` bytes.
    unsafe { read_c_text(exact.as_ptr().cast::<c_char>(), limit) }
}

#[test]
fn a_short_string_is_whole() {
    let text = read(b"pipewire\0", 64);
    assert_eq!(text, CText::Whole(b"pipewire".to_vec()));
    assert_eq!(text.whole().as_deref(), Some("pipewire"));
    assert_eq!(text.lossy(), "pipewire");
}

#[test]
fn an_empty_string_is_whole_and_empty() {
    let text = read(b"\0", 64);
    assert_eq!(text, CText::Whole(Vec::new()));
    assert_eq!(text.whole().as_deref(), Some(""));
}

#[test]
fn a_null_pointer_is_no_string() {
    // SAFETY: a null pointer is allowed.
    let text = unsafe { read_c_text(std::ptr::null(), 64) };
    assert_eq!(text, CText::Null);
    assert_eq!(text.whole(), None);
    assert_eq!(text.lossy(), "");
}

#[test]
fn no_nul_within_the_limit_reads_exactly_the_limit() {
    let text = read(b"alsaalsa", 5);
    assert_eq!(text, CText::Cut(b"alsaa".to_vec()));
    assert_eq!(text.whole(), None);
    assert_eq!(text.lossy(), "alsaa");
}

#[test]
fn a_nul_in_the_last_byte_allowed_is_whole() {
    assert_eq!(read(b"alsa\0", 5), CText::Whole(b"alsa".to_vec()));
    assert_eq!(read(b"alsa\0", 4), CText::Cut(b"alsa".to_vec()));
}

#[test]
fn nothing_past_the_nul_is_read() {
    assert_eq!(read(b"wasapi\0", 4_096), CText::Whole(b"wasapi".to_vec()));
}

#[test]
fn nothing_past_the_limit_is_read() {
    assert_eq!(read(b"wasapi", 6), CText::Cut(b"wasapi".to_vec()));
}

#[test]
fn a_character_cut_part_way_becomes_a_replacement() {
    let text = read("aé".as_bytes(), 2);
    assert_eq!(text.lossy(), "a\u{FFFD}");
}
