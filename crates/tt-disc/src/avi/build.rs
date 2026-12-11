//! Builds small AVI files for tests: a main header, a video stream and an optional sound
//! stream, with their chunks in one `movi` list.

use super::SoundFormat;

/// What a test movie holds.
#[derive(Debug, Clone)]
pub struct TestMovie<'a> {
    /// The microseconds a frame lasts.
    pub frame_microseconds: u32,
    /// The size of a frame.
    pub size: (u32, u32),
    /// The video's compression.
    pub compression: [u8; 4],
    /// The video's chunks, one a frame.
    pub frames: Vec<&'a [u8]>,
    /// The sound's format and chunks.
    pub sound: Option<(SoundFormat, Vec<&'a [u8]>)>,
}

fn chunk(name: [u8; 4], content: &[u8]) -> Vec<u8> {
    let mut bytes = name.to_vec();
    bytes.extend(u32::try_from(content.len()).expect("a small chunk").to_le_bytes());
    bytes.extend(content);
    if content.len() % 2 == 1 {
        bytes.push(0);
    }
    bytes
}

fn list(form: [u8; 4], content: &[u8]) -> Vec<u8> {
    let mut inner = form.to_vec();
    inner.extend(content);
    chunk(*b"LIST", &inner)
}

impl TestMovie<'_> {
    /// The movie as a file: stream 0 the video, stream 1 the sound, and the chunks of the two
    /// taking turns, a frame first.
    ///
    /// # Panics
    ///
    /// When a chunk or the count of frames does not fit in 32 bits.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        let frames = u32::try_from(self.frames.len()).expect("a short movie");
        let mut main = Vec::new();
        for value in [
            self.frame_microseconds,
            0,
            0,
            0,
            frames,
            0,
            0,
            0,
            self.size.0,
            self.size.1,
        ] {
            main.extend(value.to_le_bytes());
        }
        main.extend([0; 16]);
        let mut header = chunk(*b"avih", &main);
        let mut format = Vec::new();
        for value in [40, self.size.0, self.size.1] {
            format.extend(u32::to_le_bytes(value));
        }
        format.extend([1, 0, 24, 0]);
        format.extend(self.compression);
        format.extend([0; 20]);
        let mut video = chunk(*b"strh", &[b"vids".as_slice(), &[0; 52]].concat());
        video.extend(chunk(*b"strf", &format));
        header.extend(list(*b"strl", &video));
        if let Some((sound, _)) = &self.sound {
            let mut wave = Vec::new();
            wave.extend(sound.tag.to_le_bytes());
            wave.extend(sound.channels.to_le_bytes());
            wave.extend(sound.rate.to_le_bytes());
            wave.extend([0; 6]);
            wave.extend(sound.bits.to_le_bytes());
            let mut stream = chunk(*b"strh", &[b"auds".as_slice(), &[0; 52]].concat());
            stream.extend(chunk(*b"strf", &wave));
            header.extend(list(*b"strl", &stream));
        }
        let mut data = Vec::new();
        let sound: &[&[u8]] = self.sound.as_ref().map_or(&[], |(_, chunks)| chunks.as_slice());
        for index in 0..self.frames.len().max(sound.len()) {
            if let Some(frame) = self.frames.get(index) {
                data.extend(chunk(*b"00dc", frame));
            }
            if let Some(part) = sound.get(index) {
                data.extend(chunk(*b"01wb", part));
            }
        }
        let mut body = b"AVI ".to_vec();
        body.extend(list(*b"hdrl", &header));
        body.extend(chunk(*b"JUNK", &[0; 3]));
        body.extend(list(*b"movi", &data));
        body.extend(chunk(*b"idx1", &[]));
        chunk(*b"RIFF", &body)
    }
}
