//! Synthetic InstallShield cabinets of either build, with the header in a file of its own or
//! at the front of the volume.

use tt_formats::testutil::{le32, put};

use crate::cabinet::{Build, FileFlags};

/// Where the descriptor starts in a synthetic header, as in the headers on the CD.
pub const CABINET_DESCRIPTOR_AT: usize = 512;

/// An offset that leads far past the end of any header. The 1999 pressing's cabinets hold
/// this value as the name offset of an entry with no file.
const NOWHERE: usize = 4_259_842_136;

/// One file of a synthetic cabinet.
#[derive(Debug, Clone, Copy)]
pub struct CabinetFile<'a> {
    name: &'a str,
    contents: &'a [u8],
    size: usize,
    flags: FileFlags,
    stored: bool,
    directory: &'a str,
}

impl<'a> CabinetFile<'a> {
    /// A file stored as deflate chunks.
    #[must_use]
    pub const fn packed(name: &'a str, contents: &'a [u8]) -> Self {
        Self {
            name,
            contents,
            size: contents.len(),
            flags: FileFlags::COMPRESSED,
            stored: true,
            directory: "",
        }
    }

    /// A file stored as it is.
    #[must_use]
    pub const fn plain(name: &'a str, contents: &'a [u8]) -> Self {
        Self {
            flags: FileFlags::empty(),
            ..Self::packed(name, contents)
        }
    }

    /// A file of `size` bytes that the header lists and the cabinet does not hold.
    #[must_use]
    pub const fn outside(name: &'a str, size: usize) -> Self {
        Self {
            size,
            flags: FileFlags::empty(),
            stored: false,
            ..Self::packed(name, b"")
        }
    }

    /// An entry marked invalid that stands for the empty folder `folder`. Its name offset leads
    /// to no string: nowhere in the header in a cabinet of [`Build::Plain`], and to the start of
    /// the file table in one of [`Build::Checksummed`].
    #[must_use]
    pub const fn placeholder(folder: &'a str) -> Self {
        Self {
            flags: FileFlags::COMPRESSED.union(FileFlags::INVALID),
            stored: false,
            directory: folder,
            ..Self::packed("", b"")
        }
    }

    /// The same file in the folder `directory` of wherever its file group installs, its parts
    /// separated by backslashes.
    #[must_use]
    pub const fn in_directory(self, directory: &'a str) -> Self {
        Self { directory, ..self }
    }
}

/// One component of a synthetic cabinet.
#[derive(Debug, Clone, Copy)]
pub struct CabinetComponent<'a> {
    /// The component's name.
    pub name: &'a str,
    /// Where the component installs, such as `<TARGETDIR>\data`.
    pub destination: &'a str,
    /// The names of the component's file groups.
    pub groups: &'a [&'a str],
}

/// A synthetic cabinet: `groups` of files and the `components` that say where they install,
/// as `build` writes them. Packed files are cut into chunks of 10,240 bytes before deflating.
/// The directory table holds the empty folder, then each file's folder in the order met.
#[derive(Debug, Clone, Copy)]
pub struct CabinetSpec<'a> {
    /// The build whose file table the header has.
    pub build: Build,
    /// The file groups, each a name and its files.
    pub groups: &'a [(&'a str, &'a [CabinetFile<'a>])],
    /// The components.
    pub components: &'a [CabinetComponent<'a>],
}

/// The signature and the five values a header and a volume both start with: the version field
/// of `build`, the offset and size of the descriptor, and where the header ends.
fn front(build: Build, descriptor_bytes: usize, end: usize) -> Vec<u8> {
    let mut front = vec![0; CABINET_DESCRIPTOR_AT];
    put(&mut front, 0, b"ISc(");
    put(&mut front, 4, &build.raw().to_le_bytes());
    put(&mut front, 12, &le32(CABINET_DESCRIPTOR_AT));
    put(&mut front, 16, &le32(descriptor_bytes));
    put(&mut front, 20, &le32(end));
    front
}

impl CabinetSpec<'_> {
    /// The cabinet as its header and its volume, two files, as the 2000 pressing has it.
    ///
    /// # Panics
    ///
    /// When a size does not fit the format's fields.
    #[must_use]
    pub fn two_files(&self) -> (Vec<u8>, Vec<u8>) {
        let (data, placed) = self.file_data();
        let mut volume = front(self.build, 0, CABINET_DESCRIPTOR_AT);
        let header = self.header(&placed, volume.len());
        volume.extend(data);
        (header, volume)
    }

    /// The cabinet as one file, the header at the front of the volume, as the 1999 pressing has
    /// it.
    ///
    /// # Panics
    ///
    /// When a size does not fit the format's fields.
    #[must_use]
    pub fn one_file(&self) -> Vec<u8> {
        let (data, placed) = self.file_data();
        let header_bytes = self.header(&placed, 0).len();
        let mut volume = self.header(&placed, header_bytes);
        volume.extend(data);
        volume
    }

    fn files(&self) -> Vec<&CabinetFile<'_>> {
        self.groups.iter().flat_map(|(_, files)| files.iter()).collect()
    }

    /// The files' data one after another, and for each file where its data starts in that run,
    /// if the cabinet stores it, and how long the data is.
    fn file_data(&self) -> (Vec<u8>, Vec<(Option<usize>, usize)>) {
        use std::io::Write as _;

        const CHUNK_BYTES: usize = 10_240;
        let mut data = Vec::new();
        let mut placed = Vec::new();
        for file in self.files() {
            let at = data.len();
            if !file.stored {
                placed.push((None, file.size));
            } else if !file.flags.contains(FileFlags::COMPRESSED) {
                data.extend_from_slice(file.contents);
                placed.push((Some(at), file.contents.len()));
            } else {
                for chunk in file.contents.chunks(CHUNK_BYTES) {
                    let mut encoder =
                        flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                    encoder.write_all(chunk).expect("writing to memory");
                    let packed = encoder.finish().expect("writing to memory");
                    data.extend(u16::try_from(packed.len()).expect("a short chunk").to_le_bytes());
                    data.extend(packed);
                }
                placed.push((Some(at), data.len() - at));
            }
        }
        (data, placed)
    }

    /// The file table and how many directories it has: the offsets of the directory names and
    /// of the file descriptors, the directory names, the descriptors one after another and then
    /// the files' names.
    fn file_table(&self, placed: &[(Option<usize>, usize)], data_at: usize) -> (Vec<u8>, usize) {
        use md5::{Digest as _, Md5};

        const DATA_OFFSET_AT: usize = 38;
        let descriptor_bytes = match self.build {
            Build::Plain => 42,
            Build::Checksummed => 58,
        };
        let files = self.files();
        let mut directories = vec![""];
        for file in &files {
            if !directories.contains(&file.directory) {
                directories.push(file.directory);
            }
        }
        let mut table = vec![0; (directories.len() + files.len()) * 4];
        for (index, directory) in directories.iter().enumerate() {
            let at = table.len();
            put(&mut table, index * 4, &le32(at));
            table.extend(directory.as_bytes());
            table.push(0);
        }
        let descriptors_at = table.len();
        let names_at = descriptors_at + files.len() * descriptor_bytes;
        let mut names = Vec::new();
        for (index, (file, (data, packed_size))) in files.iter().zip(placed).enumerate() {
            let at = table.len();
            put(&mut table, (directories.len() + index) * 4, &le32(at));
            if file.flags.contains(FileFlags::INVALID) {
                table.extend(match self.build {
                    Build::Plain => le32(NOWHERE),
                    Build::Checksummed => [0; 4],
                });
            } else {
                table.extend(le32(names_at + names.len()));
                names.extend(file.name.as_bytes());
                names.push(0);
            }
            let directory = directories
                .iter()
                .position(|directory| *directory == file.directory);
            table.extend(le32(directory.expect("every folder is in the table")));
            table.extend(file.flags.bits().to_le_bytes());
            table.extend(le32(file.size));
            table.extend(le32(*packed_size));
            table.resize(at + DATA_OFFSET_AT, 0);
            table.extend(le32(data.map_or(0, |data| data_at + data)));
            if self.build == Build::Checksummed {
                table.extend(Md5::digest(file.contents));
            }
        }
        table.extend(names);
        (table, directories.len())
    }

    /// The header, with the files' data starting `data_at` bytes into the volume.
    fn header(&self, placed: &[(Option<usize>, usize)], data_at: usize) -> Vec<u8> {
        const DESCRIPTOR_BYTES: usize = 630;
        const GROUP_OFFSETS_AT: usize = 62;
        const LINK_BYTES: usize = 12;
        const GROUP_BYTES: usize = 84;

        let mut descriptor = vec![0; DESCRIPTOR_BYTES];
        let mut first_file = 0;
        let mut previous_link = None;
        for (name, members) in self.groups {
            let link = descriptor.len();
            let group = link + LINK_BYTES;
            let name_at = group + GROUP_BYTES;
            match previous_link {
                None => put(&mut descriptor, GROUP_OFFSETS_AT, &le32(link)),
                Some(previous) => put(&mut descriptor, previous + 8, &le32(link)),
            }
            previous_link = Some(link);
            descriptor.extend(le32(name_at));
            descriptor.extend(le32(group));
            descriptor.extend(le32(0));
            let mut record = vec![0; GROUP_BYTES];
            put(&mut record, 0, &le32(name_at));
            put(&mut record, 76, &le32(first_file));
            put(&mut record, 80, &le32(first_file + members.len() - 1));
            descriptor.extend(record);
            descriptor.extend(name.as_bytes());
            descriptor.push(0);
            first_file += members.len();
        }

        components(&mut descriptor, self.components);

        let (table, directory_count) = self.file_table(placed, data_at);
        let table_at = descriptor.len();
        put(&mut descriptor, 12, &le32(table_at));
        put(&mut descriptor, 20, &le32(table.len()));
        put(&mut descriptor, 28, &le32(directory_count));
        put(&mut descriptor, 40, &le32(self.files().len()));
        descriptor.extend(table);

        let mut header = front(
            self.build,
            descriptor.len(),
            CABINET_DESCRIPTOR_AT + descriptor.len(),
        );
        header.extend(descriptor);
        header
    }
}

/// Appends `components` to a cabinet descriptor as one list hanging off the first of the 71
/// component list heads. A component with no file groups gets a group table that is nowhere
/// in the header.
fn components(descriptor: &mut Vec<u8>, components: &[CabinetComponent<'_>]) {
    const COMPONENT_OFFSETS_AT: usize = 346;
    const LINK_BYTES: usize = 12;
    const COMPONENT_BYTES: usize = 118;

    let string = |descriptor: &mut Vec<u8>, text: &str| {
        let at = descriptor.len();
        descriptor.extend(text.as_bytes());
        descriptor.push(0);
        at
    };
    let mut previous_link = None;
    for component in components {
        let name_at = string(descriptor, component.name);
        let destination_at = string(descriptor, component.destination);
        let group_names: Vec<usize> = component
            .groups
            .iter()
            .map(|group| string(descriptor, group))
            .collect();
        let group_table_at = if group_names.is_empty() {
            NOWHERE
        } else {
            descriptor.len()
        };
        descriptor.extend(group_names.into_iter().flat_map(le32));
        let link = descriptor.len();
        match previous_link {
            None => put(descriptor, COMPONENT_OFFSETS_AT, &le32(link)),
            Some(previous) => put(descriptor, previous + 8, &le32(link)),
        }
        previous_link = Some(link);
        descriptor.extend(le32(name_at));
        descriptor.extend(le32(link + LINK_BYTES));
        descriptor.extend(le32(0));
        let mut record = vec![0; COMPONENT_BYTES];
        put(&mut record, 0, &le32(name_at));
        put(&mut record, 28, &le32(destination_at));
        let group_count = u16::try_from(component.groups.len()).expect("a short list of groups");
        put(&mut record, 112, &group_count.to_le_bytes());
        put(&mut record, 114, &le32(group_table_at));
        descriptor.extend(record);
    }
}

/// A cabinet of [`Build::Checksummed`] as its header and its volume, holding `groups` of files
/// and no components. See [`CabinetSpec`].
///
/// # Panics
///
/// When a size does not fit the format's fields.
#[must_use]
pub fn cabinet(groups: &[(&str, &[CabinetFile<'_>])]) -> (Vec<u8>, Vec<u8>) {
    cabinet_with_components(groups, &[])
}

/// A cabinet of [`Build::Checksummed`] as its header and its volume, holding `groups` of files
/// and the `components` that say where they install. See [`CabinetSpec`].
///
/// # Panics
///
/// When a size does not fit the format's fields.
#[must_use]
pub fn cabinet_with_components(
    groups: &[(&str, &[CabinetFile<'_>])],
    components: &[CabinetComponent<'_>],
) -> (Vec<u8>, Vec<u8>) {
    CabinetSpec {
        build: Build::Checksummed,
        groups,
        components,
    }
    .two_files()
}
