//! Which release of the game a set of unpacked files is, and the files of a release whose
//! contents are known.

use tt_formats::hash::{Digest, hex};

/// A release of the game the engine supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Release {
    /// The retail CD-ROM. Its two pressings, of 1999 and of 2000, install the same files.
    Retail,
}

/// A file of a release whose contents are known: the game's program or a file the unpack
/// writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KnownFile<'a> {
    /// Where the installer puts the file, relative to the game's folder, with `/` between the
    /// parts.
    pub path: &'a str,
    /// The file's length.
    pub bytes: u64,
    /// The SHA-256 of the file's contents, as lower-case hex.
    pub sha256: &'a str,
}

impl KnownFile<'_> {
    /// Whether a file of `bytes` bytes whose contents hash to `sha256` is this one.
    #[must_use]
    pub fn matches(&self, bytes: u64, sha256: &Digest) -> bool {
        bytes == self.bytes && hex(sha256) == self.sha256
    }
}

/// The file of `known` installed at `path`, if it has one. The path is matched exactly.
#[must_use]
pub fn known_file<'a>(known: &'a [KnownFile<'a>], path: &str) -> Option<&'a KnownFile<'a>> {
    known.iter().find(|file| file.path == path)
}

/// The files of the retail release, the same from either pressing: the game's program, which
/// the unpack reads the movies' frame from, and the 18 files the unpack writes.
const RETAIL_FILES: [KnownFile<'static>; 19] = [
    KnownFile {
        path: "tanktics.exe",
        bytes: 1_265_152,
        sha256: "91420e7722daebd0adeb8d70aead274be577efc666f5c9a6d364848745679f87",
    },
    KnownFile {
        path: "usamap.txt",
        bytes: 2_004,
        sha256: "cad1eec4ae5937eba8ebc9cf6c8d30a72cfbb0bb584d97a3f2553ebc8a4b90f2",
    },
    KnownFile {
        path: "data/tankdata.bin",
        bytes: 26_587_019,
        sha256: "65e90b5f90706821a297b86010d70d7eabf01b66109f24f3026b83b275ca9f6f",
    },
    KnownFile {
        path: "data/audio/futlose.wav",
        bytes: 471_180,
        sha256: "1018ee221996ad225f6b24495aeeb963b1b3b8185d84399dae1c1ad1096043ec",
    },
    KnownFile {
        path: "data/audio/futwin.wav",
        bytes: 1_178_504,
        sha256: "e931e6ff910e64925bfe36a75928218d7b7591d759443cf5921304f6efd8e7fa",
    },
    KnownFile {
        path: "data/audio/medlose.wav",
        bytes: 346_936,
        sha256: "01aa3c1b2d352350c2a2db5a4abc9b120ea15517f7cb74331223e6570a018491",
    },
    KnownFile {
        path: "data/audio/medwin.wav",
        bytes: 781_668,
        sha256: "6891c1dc8de3a44e8bca741318d95d804b651c1d2462c48eb6d1e995d670101f",
    },
    KnownFile {
        path: "data/audio/modlose.wav",
        bytes: 493_048,
        sha256: "9ec245f033aa5567a2d9be9210db9d13eb4b72b92893b880a9693c4a3d4d3a34",
    },
    KnownFile {
        path: "data/audio/modwin.wav",
        bytes: 744_876,
        sha256: "28600d3bfce66451dd626f28546ea7b53d84c5e6a3f69dbab4b4652f63deacd0",
    },
    KnownFile {
        path: "data/audio/prtheal.wav",
        bytes: 140_908,
        sha256: "9f978154c4e9b21862786096cc7409ca981314354cf46482773bab4665b09389",
    },
    KnownFile {
        path: "data/audio/stnlose.wav",
        bytes: 445_784,
        sha256: "31f940a3a584a81418cc22aa4c096fc93d58e5a8e1dbd7f1257d49b9e030cc41",
    },
    KnownFile {
        path: "data/audio/stnwin.wav",
        bytes: 1_198_816,
        sha256: "a00e17cb7e6ad3474e05e2433a1c453aad11c595ebbc31ad899f2b6614fab3b7",
    },
    KnownFile {
        path: "data/movies/dmaman.avi",
        bytes: 4_040_878,
        sha256: "72079f70f8be0dba3a8e1a6fba097d9c9f89626cca145fa9d14d701a94250927",
    },
    KnownFile {
        path: "data/movies/dragon.avi",
        bytes: 11_449_262,
        sha256: "6ccfd1d82879c267744cdd95a93a90aa1bd7611ef077567e1a82f4b03420aa83",
    },
    KnownFile {
        path: "data/movies/exit.avi",
        bytes: 3_822_514,
        sha256: "3e52fb685b6d75f0e42f600c9d2a358ef61ede8dee29c977152260436b7ff6ab",
    },
    KnownFile {
        path: "data/movies/heli.avi",
        bytes: 5_883_630,
        sha256: "c795cb2046b7c3be5a9982494c367885da544e03388db2bea8dac1c5433c3c29",
    },
    KnownFile {
        path: "data/movies/inter.avi",
        bytes: 3_829_902,
        sha256: "d83ac6c894345bf51cfce2a676d3b78868747127fd44e5f66f205ac2cdee92d0",
    },
    KnownFile {
        path: "data/movies/intro.avi",
        bytes: 21_824_110,
        sha256: "a11dc69516fd4002b54f0102e3b1988bc3116e3fcdc0c66fa00f68d8f86d3eaa",
    },
    KnownFile {
        path: "data/movies/saucer.avi",
        bytes: 10_516_626,
        sha256: "6f372664e76c9373d431e2cbaabb66f5e9d2c50967981ecef92d78b44c6ba607",
    },
];

impl Release {
    /// Every supported release.
    pub const ALL: [Self; 1] = [Self::Retail];

    /// Where the installer puts `tankdata.bin`, the file that names the release.
    pub const TANKDATA: &'static str = "data/tankdata.bin";

    /// The release's files whose contents are known.
    #[must_use]
    pub const fn files(self) -> &'static [KnownFile<'static>] {
        match self {
            Self::Retail => &RETAIL_FILES,
        }
    }

    /// The release whose `tankdata.bin` has the SHA-256 `tankdata`, if it is a supported one.
    /// That file holds every graphic, table and level, so it decides what the engine plays.
    #[must_use]
    pub fn identify(tankdata: &Digest) -> Option<Self> {
        let found = hex(tankdata);
        Self::ALL.into_iter().find(|release| {
            known_file(release.files(), Self::TANKDATA).is_some_and(|file| file.sha256 == found)
        })
    }

    /// The release's name, for messages.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Retail => "the retail CD-ROM",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The digest `sha256` writes in hex.
    fn digest(sha256: &str) -> Digest {
        let bytes: Vec<u8> = (0..32)
            .map(|byte| u8::from_str_radix(&sha256[byte * 2..byte * 2 + 2], 16).unwrap())
            .collect();
        bytes.try_into().unwrap()
    }

    #[test]
    fn only_the_known_hash_is_a_release() {
        let tankdata = known_file(Release::Retail.files(), Release::TANKDATA).unwrap();
        assert_eq!(Release::identify(&digest(tankdata.sha256)), Some(Release::Retail));
        assert_eq!(Release::identify(&[0; 32]), None);
        assert_eq!(Release::Retail.name(), "the retail CD-ROM");
    }

    #[test]
    fn every_known_file_has_a_path_of_its_own_and_a_whole_hash() {
        let files = Release::Retail.files();
        for (index, file) in files.iter().enumerate() {
            assert!(
                files[..index].iter().all(|other| other.path != file.path),
                "{}",
                file.path
            );
            assert_eq!(file.path, file.path.to_lowercase(), "{}", file.path);
            assert!(file.matches(file.bytes, &digest(file.sha256)), "{}", file.path);
            assert!(
                !file.matches(file.bytes + 1, &digest(file.sha256)),
                "{}",
                file.path
            );
            assert!(!file.matches(file.bytes, &[0; 32]), "{}", file.path);
        }
    }
}
