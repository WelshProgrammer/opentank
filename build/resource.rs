//! A Windows resource file (`.res`) that holds an icon, made from an `.ico` file. The MSVC
//! linker takes a `.res` file as one of its inputs and puts its resources in the program.

/// The resource types of one image of an icon and of the group that lists them.
const ICON: u16 = 3;
const GROUP_ICON: u16 = 14;

/// The number the icon group is known by. Explorer shows a program's first group.
const GROUP_NAME: u16 = 1;

/// The memory flags `rc` gives icons and their group: movable and discardable, and pure
/// for the group. They are masks.
const ICON_FLAGS: u16 = 0x1010;
const GROUP_FLAGS: u16 = 0x1030;

/// English (United States), the language `rc` gives resources by default.
const LANGUAGE: u16 = 1033;

/// What stands before a resource type or name given by number.
const BY_NUMBER: u16 = 0xFFFF;

/// The bytes of a resource's header when its type and name are numbers.
const HEADER_BYTES: u32 = 32;

/// The bytes of an `.ico` file's header and of each entry of its directory.
const ICO_HEADER_BYTES: usize = 6;
const ICO_ENTRY_BYTES: usize = 16;

/// The type an `.ico` file's header gives: an icon, where 2 is a cursor.
const ICO_TYPE: u16 = 1;

/// The bytes of an entry that a group's entry copies: width, height, colours, a reserved
/// byte, planes, bits a pixel and the image's length.
const SHARED_ENTRY_BYTES: usize = 12;

/// A resource's data starts and ends on a multiple of this many bytes.
const ALIGNMENT: usize = 4;

/// The resource file of the icon in `ico`: each of its images as an icon resource,
/// numbered from 1, and the group that lists them.
///
/// # Errors
///
/// What is wrong with `ico` when it is not an icon file whose images lie inside it.
pub fn icon_resource(ico: &[u8]) -> Result<Vec<u8>, String> {
    let word = |at: usize| {
        ico.get(at..at + 2)
            .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
    };
    let long = |at: usize| {
        ico.get(at..at + 4)
            .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    };
    if word(0) != Some(0) || word(2) != Some(ICO_TYPE) {
        return Err("the file is not an icon file".to_owned());
    }
    let count = word(4).ok_or("the file ends in its header")?;
    let mut resource = Vec::new();
    entry(&mut resource, (0, 0), 0, &[]);
    let mut group = Vec::new();
    group.extend(0_u16.to_le_bytes());
    group.extend(ICO_TYPE.to_le_bytes());
    group.extend(count.to_le_bytes());
    for (index, name) in (0..usize::from(count)).zip(1_u16..) {
        let at = ICO_HEADER_BYTES + index * ICO_ENTRY_BYTES;
        let shared = ico
            .get(at..at + SHARED_ENTRY_BYTES)
            .ok_or("the file ends in its directory")?;
        let length = long(at + 8).ok_or("the file ends in its directory")?;
        let offset = long(at + SHARED_ENTRY_BYTES).ok_or("the file ends in its directory")?;
        let start = usize::try_from(offset).map_err(|error| error.to_string())?;
        let end = start
            .checked_add(usize::try_from(length).map_err(|error| error.to_string())?)
            .ok_or("an image is too long")?;
        let image = ico
            .get(start..end)
            .ok_or_else(|| format!("image {name} lies outside the file"))?;
        entry(&mut resource, (ICON, name), ICON_FLAGS, image);
        group.extend(shared);
        group.extend(name.to_le_bytes());
    }
    entry(&mut resource, (GROUP_ICON, GROUP_NAME), GROUP_FLAGS, &group);
    Ok(resource)
}

/// Adds a resource of the type and name `(kind, name)` to `resource`. The file starts with
/// one of type and name 0 and no data, as `rc` writes it.
fn entry(resource: &mut Vec<u8>, (kind, name): (u16, u16), flags: u16, data: &[u8]) {
    let length = u32::try_from(data.len()).unwrap_or(u32::MAX);
    resource.extend(length.to_le_bytes());
    resource.extend(HEADER_BYTES.to_le_bytes());
    for number in [kind, name] {
        resource.extend(BY_NUMBER.to_le_bytes());
        resource.extend(number.to_le_bytes());
    }
    resource.extend(0_u32.to_le_bytes());
    resource.extend(flags.to_le_bytes());
    resource.extend(if kind == 0 { 0 } else { LANGUAGE }.to_le_bytes());
    resource.extend(0_u32.to_le_bytes());
    resource.extend(0_u32.to_le_bytes());
    resource.extend(data);
    resource.resize(resource.len().next_multiple_of(ALIGNMENT), 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The resource header's fields, read back: data length, header length, type, name,
    /// memory flags and language.
    fn header(resource: &[u8], at: usize) -> (u32, u32, u16, u16, u16, u16) {
        let word = |at: usize| u16::from_le_bytes([resource[at], resource[at + 1]]);
        let long = |at: usize| u32::from_le_bytes(resource[at..at + 4].try_into().unwrap());
        assert_eq!((word(at + 8), word(at + 12)), (BY_NUMBER, BY_NUMBER));
        (
            long(at),
            long(at + 4),
            word(at + 10),
            word(at + 14),
            word(at + 20),
            word(at + 22),
        )
    }

    /// An icon file of two made-up images, of 3 and 4 bytes.
    fn ico() -> Vec<u8> {
        let mut ico = vec![0, 0, 1, 0, 2, 0];
        let first = ICO_HEADER_BYTES + 2 * ICO_ENTRY_BYTES;
        for (side, length, offset) in [(16_u8, 3_u32, first), (32, 4, first + 3)] {
            ico.extend([side, side, 0, 0, 1, 0, 32, 0]);
            ico.extend(length.to_le_bytes());
            ico.extend(u32::try_from(offset).unwrap().to_le_bytes());
        }
        ico.extend(b"abcdefg");
        ico
    }

    #[test]
    fn each_image_becomes_an_icon_and_the_group_lists_them() {
        let resource = icon_resource(&ico()).unwrap();
        assert_eq!(header(&resource, 0), (0, 32, 0, 0, 0, 0));
        assert_eq!(header(&resource, 32), (3, 32, ICON, 1, ICON_FLAGS, LANGUAGE));
        assert_eq!(&resource[64..68], b"abc\0");
        assert_eq!(header(&resource, 68), (4, 32, ICON, 2, ICON_FLAGS, LANGUAGE));
        assert_eq!(&resource[100..104], b"defg");
        assert_eq!(
            header(&resource, 104),
            (6 + 2 * 14, 32, GROUP_ICON, GROUP_NAME, GROUP_FLAGS, LANGUAGE)
        );
        let group = &resource[136..];
        assert_eq!(&group[..6], [0, 0, 1, 0, 2, 0]);
        assert_eq!(&group[6..20], [16, 16, 0, 0, 1, 0, 32, 0, 3, 0, 0, 0, 1, 0]);
        assert_eq!(&group[20..34], [32, 32, 0, 0, 1, 0, 32, 0, 4, 0, 0, 0, 2, 0]);
        assert_eq!(resource.len() % ALIGNMENT, 0);
        assert_eq!(resource.len(), 136 + 36);
    }

    #[test]
    fn a_file_that_is_no_icon_or_points_outside_itself_is_refused() {
        assert!(icon_resource(b"").is_err());
        assert!(icon_resource(&[0, 0, 2, 0, 0, 0]).is_err());
        let mut short = ico();
        short.truncate(short.len() - 1);
        assert_eq!(
            icon_resource(&short),
            Err("image 2 lies outside the file".to_owned())
        );
        assert!(icon_resource(&ico()[..20]).is_err());
    }

    #[test]
    fn the_programs_icon_holds_eight_images() {
        let resource = icon_resource(include_bytes!("../res/icons/OTNK.ico")).unwrap();
        let mut at = 0;
        let mut kinds = Vec::new();
        while at < resource.len() {
            let (length, header_length, kind, ..) = header(&resource, at);
            kinds.push(kind);
            at += usize::try_from(header_length + length)
                .unwrap()
                .next_multiple_of(ALIGNMENT);
        }
        assert_eq!(at, resource.len());
        assert_eq!(
            kinds,
            [0, ICON, ICON, ICON, ICON, ICON, ICON, ICON, ICON, GROUP_ICON]
        );
    }
}
