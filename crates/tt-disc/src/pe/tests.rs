use super::build::{PE_AT, image};
use super::*;

/// Where the resource table's address lies in a PE32 test image.
const RESOURCES_AT: usize = PE_AT + 4 + FILE_HEADER + PE32_DIRECTORIES + RESOURCE_DIRECTORY * DATA_DIRECTORY;

#[test]
fn a_numbered_resource_is_found_by_type_and_number_in_its_first_language() {
    for plus in [false, true] {
        let bytes = image(plus, &[(121, b"x"), (122, b"the bitmap")]);
        assert_eq!(
            resource(&bytes, BITMAP, 122),
            Ok(&b"the bitmap"[..]),
            "PE32+ {plus}"
        );
        assert_eq!(resource(&bytes, BITMAP, 121), Ok(&b"x"[..]));
        assert_eq!(
            resource(&bytes, BITMAP, 120),
            Err(Error::Missing {
                kind: BITMAP,
                number: 120
            })
        );
        assert!(matches!(resource(&bytes, 3, 122), Err(Error::Missing { .. })));
    }
}

#[test]
fn an_image_that_is_not_pe_or_points_outside_itself_is_an_error() {
    let bytes = image(false, &[(122, b"the bitmap")]);
    assert_eq!(resource(b"not a program", BITMAP, 122), Err(Error::NotPe));
    let mut other = bytes.clone();
    other[PE_AT] = b'N';
    assert_eq!(resource(&other, BITMAP, 122), Err(Error::NotPe));
    let mut magic = bytes.clone();
    magic[PE_AT + 4 + FILE_HEADER..][..2].copy_from_slice(&1_u16.to_le_bytes());
    assert_eq!(resource(&magic, BITMAP, 122), Err(Error::Magic(1)));
    let cut = &bytes[..bytes.len() - 4];
    assert!(matches!(resource(cut, BITMAP, 122), Err(Error::Truncated(_))));
    let mut none = bytes.clone();
    none[RESOURCES_AT..][..4].copy_from_slice(&[0; 4]);
    assert_eq!(resource(&none, BITMAP, 122), Err(Error::NoResources));
    let mut moved = bytes;
    moved[RESOURCES_AT..][..4].copy_from_slice(&1_u32.to_le_bytes());
    assert_eq!(resource(&moved, BITMAP, 122), Err(Error::Unmapped(1)));
}
