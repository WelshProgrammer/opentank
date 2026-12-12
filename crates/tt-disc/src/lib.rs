//! Readers for the Tanktics CD image and the containers on it: the image's tracks, the ISO 9660
//! volume of its data track, the InstallShield cabinet, and the bitmaps, movies and program
//! resources the cabinet holds.
//!
//! The [`disc`] readers open a CD image on disk and [`installer`] finds the game's cabinet on an
//! image or a mounted CD. Every other reader takes bytes or a reader the caller supplies and
//! returns plain Rust types. No reader panics on malformed input or allocates
//! more than its input can justify.
//!
//! No game data ships with this crate; players supply their own copy.

#![forbid(unsafe_code)]

pub mod avi;
pub mod bmp;
pub mod cabinet;
pub mod disc;
pub mod installer;
pub mod iso9660;
pub mod pe;
#[cfg(any(test, feature = "test-support"))]
pub mod testutil;
