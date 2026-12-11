//! Builds small Portable Executable images for tests: headers, one section and a resource
//! table of bitmaps.

use super::{
    BITMAP, DATA_DIRECTORY, FILE_HEADER, HIGH_BIT, NAMED_COUNT_AT, NUMBERED_COUNT_AT, OPTIONAL_SIZE_AT,
    PE32_DIRECTORIES, PE32_DIRECTORY_COUNT_AT, PE32_PLUS_DIRECTORIES, PE32_PLUS_DIRECTORY_COUNT_AT,
    RAW_OFFSET_AT, RAW_SIZE_AT, RESOURCE_DIRECTORY, RESOURCE_ENTRY, RESOURCE_HEADER, SECTION_COUNT_AT,
    SIGNATURE, SIGNATURE_OFFSET_AT, VIRTUAL_ADDRESS_AT, VIRTUAL_SIZE_AT,
};

/// Where a test image puts its signature, its section's data and the section's address.
pub const PE_AT: usize = 64;
const RAW_OFFSET: usize = 512;
const SECTION_ADDRESS: u32 = 4_096;

/// The language every resource of a test image is in: English, United Kingdom.
const LANGUAGE: u32 = 2_057;

fn to_u32(value: usize) -> u32 {
    u32::try_from(value).expect("a small test image")
}

fn put(bytes: &mut Vec<u8>, at: usize, value: &[u8]) {
    if bytes.len() < at + value.len() {
        bytes.resize(at + value.len(), 0);
    }
    bytes[at..at + value.len()].copy_from_slice(value);
}

fn put_word(bytes: &mut Vec<u8>, at: usize, value: u32) {
    put(bytes, at, &value.to_le_bytes());
}

fn put_half(bytes: &mut Vec<u8>, at: usize, value: u16) {
    put(bytes, at, &value.to_le_bytes());
}

/// Writes a directory at `at` of `table` with `named` entries, each with a name, then the
/// numbered `entries`, each its identifier and offset.
fn directory(table: &mut Vec<u8>, at: usize, named: &[u32], entries: &[(u32, u32)]) {
    let count = |count: usize| u16::try_from(count).expect("a small directory");
    put_half(table, at + NAMED_COUNT_AT, count(named.len()));
    put_half(table, at + NUMBERED_COUNT_AT, count(entries.len()));
    let all = named
        .iter()
        .map(|offset| (HIGH_BIT, *offset))
        .chain(entries.iter().copied());
    for (index, (id, offset)) in all.enumerate() {
        let entry = at + RESOURCE_HEADER + index * RESOURCE_ENTRY;
        put_word(table, entry, id);
        put_word(table, entry + 4, offset);
    }
}

/// A PE32 image, or PE32+ when `plus`, whose resource table holds `bitmaps`, each its number
/// and its bytes in one language. The name directory also has an entry with a name, ahead
/// of the numbered ones, as a lookup by number has to pass over.
#[must_use]
pub fn image(plus: bool, bitmaps: &[(u32, &[u8])]) -> Vec<u8> {
    let names = RESOURCE_HEADER + RESOURCE_ENTRY;
    let languages = names + RESOURCE_HEADER + RESOURCE_ENTRY * (bitmaps.len() + 1);
    let language_size = RESOURCE_HEADER + RESOURCE_ENTRY;
    let entries = languages + language_size * bitmaps.len();
    let mut data = entries + 16 * bitmaps.len();
    let mut table = Vec::new();
    directory(&mut table, 0, &[], &[(BITMAP, HIGH_BIT | to_u32(names))]);
    let numbered: Vec<(u32, u32)> = (0..bitmaps.len())
        .map(|index| {
            (
                bitmaps[index].0,
                HIGH_BIT | to_u32(languages + language_size * index),
            )
        })
        .collect();
    directory(&mut table, names, &[HIGH_BIT | to_u32(languages)], &numbered);
    for (index, (_, bytes)) in bitmaps.iter().enumerate() {
        let entry = entries + 16 * index;
        directory(
            &mut table,
            languages + language_size * index,
            &[],
            &[(LANGUAGE, to_u32(entry))],
        );
        put_word(&mut table, entry, SECTION_ADDRESS + to_u32(data));
        put_word(&mut table, entry + 4, to_u32(bytes.len()));
        put(&mut table, data, bytes);
        data += bytes.len();
    }

    let (directories, count_at, optional_size) = if plus {
        (PE32_PLUS_DIRECTORIES, PE32_PLUS_DIRECTORY_COUNT_AT, 240)
    } else {
        (PE32_DIRECTORIES, PE32_DIRECTORY_COUNT_AT, 224)
    };
    let mut bytes = b"MZ".to_vec();
    put_word(&mut bytes, SIGNATURE_OFFSET_AT, to_u32(PE_AT));
    put(&mut bytes, PE_AT, SIGNATURE);
    let header = PE_AT + SIGNATURE.len();
    put_half(&mut bytes, header + SECTION_COUNT_AT, 1);
    put_half(&mut bytes, header + OPTIONAL_SIZE_AT, optional_size);
    let optional = header + FILE_HEADER;
    put_half(
        &mut bytes,
        optional,
        if plus { super::PE32_PLUS } else { super::PE32 },
    );
    put_word(&mut bytes, optional + count_at, 16);
    put_word(
        &mut bytes,
        optional + directories + RESOURCE_DIRECTORY * DATA_DIRECTORY,
        SECTION_ADDRESS,
    );
    let section = optional + usize::from(optional_size);
    put(&mut bytes, section, b".rsrc\0\0\0");
    let size = to_u32(table.len());
    put_word(&mut bytes, section + VIRTUAL_SIZE_AT, size);
    put_word(&mut bytes, section + VIRTUAL_ADDRESS_AT, SECTION_ADDRESS);
    put_word(&mut bytes, section + RAW_SIZE_AT, size);
    put_word(&mut bytes, section + RAW_OFFSET_AT, to_u32(RAW_OFFSET));
    put(&mut bytes, RAW_OFFSET, &table);
    bytes
}
