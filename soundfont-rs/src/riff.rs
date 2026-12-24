//! Utilities for reading RIFF-formatted files

// (Based on `riff` MIT crate: Copyright 2018 Francesco Bertolaccini)

use std::{
    fmt,
    io::{Read, Seek, SeekFrom},
};

pub struct ScratchReader<T> {
    /// Scratch buffer
    buff: Vec<u8>,
    io: T,
}

impl<T> ScratchReader<T> {
    pub fn new(io: T) -> Self {
        Self {
            buff: Vec::new(),
            io,
        }
    }
}

impl<T: Read> Read for ScratchReader<T> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.io.read(buf)
    }
}

impl<T: Seek> Seek for ScratchReader<T> {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        self.io.seek(pos)
    }
}

/// A chunk id, also known as FourCC
#[derive(PartialEq, Eq, Clone, Copy, Hash)]
pub struct ChunkId([u8; 4]);

macro_rules! def_ids {
    (
        $(
            $(#[doc = $doc:expr])?
            $ident: ident
        ),*
        // trailing comma
        $(,)?
    ) => {
        $(
            $(#[doc = $doc])?
            #[allow(non_upper_case_globals)]
            pub const $ident: Self = Self({
                let v = stringify!($ident).as_bytes();
                [v[0], v[1], v[2], v[3]]
            });
        )*
    };
}

impl ChunkId {
    // 3.1 General RIFF File Structure
    def_ids![RIFF, LIST];

    // 4.1 SoundFont 2 RIFF File Format Level 0

    def_ids![
        /// RIFF form header
        sfbk,
    ];

    // RIFF(sfbk)
    def_ids![
        /// Supplemental Information
        INFO,
        /// The Sample Binary Data
        sdta,
        /// The Preset, Instrument, and Sample Header data
        pdta,
    ];

    // 4.2 SoundFont 2 RIFF File Format Level 1

    // List(INFO)
    def_ids![
        /// Refers to the version of the Sound Font RIFF file
        ifil,
        /// Refers to the target Sound Engine
        isng,
        /// Refers to the Sound Font Bank Name
        INAM,
        /// Refers to the Sound ROM Name
        irom,
        /// Refers to the Sound ROM Version
        iver,
        /// Refers to the Date of Creation of the Bank
        ICRD,
        /// Sound Designers and Engineers for the Bank
        IENG,
        /// Product for which the Bank was intended
        IPRD,
        /// Contains any Copyright message
        ICOP,
        /// Contains any Comments on the Bank
        ICMT,
        /// The SoundFont tools used to create and alter the bank
        ISFT,
    ];

    // List(sdta)
    def_ids![
        /// The Digital Audio Samples for the upper 16 bits
        smpl,
        /// The Digital Audio Samples for the lower 8 bits
        sm24,
    ];

    // List(pdta)
    def_ids![
        /// The Preset Headers
        phdr,
        /// The Preset Index list
        pbag,
        /// The Preset Modulator list
        pmod,
        /// The Preset Generator list
        pgen,
        /// The Instrument Names and Indices
        inst,
        /// The Instrument Index list
        ibag,
        /// The Instrument Modulator list
        imod,
        /// The Instrument Generator list
        igen,
        /// The Sample Headers
        shdr,
    ];

    /// Whether a SoundFont has chunks with this ID in one of its lists
    #[rustfmt::skip]
    fn is_list_member(self) -> bool {
        matches!(
            self,
            Self::LIST
                | Self::ifil | Self::isng | Self::INAM | Self::irom | Self::iver | Self::ICRD
                | Self::IENG | Self::IPRD | Self::ICOP | Self::ICMT | Self::ISFT
                | Self::smpl | Self::sm24
                | Self::phdr | Self::pbag | Self::pmod | Self::pgen
                | Self::inst | Self::ibag | Self::imod | Self::igen | Self::shdr
        )
    }
}

impl fmt::Debug for ChunkId {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> fmt::Result {
        if let Ok(v) = std::str::from_utf8(&self.0) {
            write!(f, "{v:?}")
        } else {
            write!(f, "{:?}", self.0)
        }
    }
}

/// A RIFF chunk
#[derive(PartialEq, Eq, Debug)]
pub struct Chunk {
    pos: u64,
    id: ChunkId,
    len: u32,
}

/// An iterator over the children of a `Chunk`
pub struct Iter {
    end: u64,
    cur: u64,
}

impl Iter {
    pub fn next<T: Seek + Read>(&mut self, stream: &mut T) -> Option<std::io::Result<Chunk>> {
        if self.cur >= self.end {
            return None;
        }

        let chunk = match Chunk::read(stream, self.cur) {
            Ok(chunk) => chunk,
            Err(err) => return Some(Err(err)),
        };

        self.cur = chunk.content_offset() + chunk.len() as u64;

        // A chunk of odd length has a padding byte after it. Some SF3 files lack it,
        // such as FluidR3Mono_GM.sf3, and have the next chunk's ID there. No padding
        // byte before an ID looks like another ID.
        if chunk.len() % 2 == 1 && self.cur < self.end {
            let mut next = [0; 4];
            let read = stream
                .seek(SeekFrom::Start(self.cur))
                .and_then(|_| stream.read_exact(&mut next));
            // Reading the next chunk reports an error, if there is a next chunk.
            if read.is_err() || !ChunkId(next).is_list_member() {
                self.cur += 1;
            }
        }

        Some(Ok(chunk))
    }
}

impl Chunk {
    /// Returns the `ChunkId` of this chunk.
    pub fn id(&self) -> ChunkId {
        self.id
    }

    /// Returns the number of bytes in this chunk.
    pub fn len(&self) -> u32 {
        self.len
    }

    /// Returns the content offset of this chunk from the start of the stream.
    pub fn content_offset(&self) -> u64 {
        self.pos + 8
    }

    /// Reads the chunk type of this chunk.
    ///
    /// Generally only valid for `RIFF` and `LIST` chunks.
    pub fn read_type<T>(&self, stream: &mut T) -> std::io::Result<ChunkId>
    where
        T: Read + Seek,
    {
        stream.seek(SeekFrom::Start(self.pos + 8))?;

        let mut fourcc: [u8; 4] = [0; 4];
        stream.read_exact(&mut fourcc)?;

        Ok(ChunkId(fourcc))
    }

    /// Reads a chunk from the specified position in the stream.
    pub fn read<T>(stream: &mut T, pos: u64) -> std::io::Result<Chunk>
    where
        T: Read + Seek,
    {
        stream.seek(SeekFrom::Start(pos))?;

        let mut fourcc: [u8; 4] = [0; 4];
        stream.read_exact(&mut fourcc)?;

        let mut len: [u8; 4] = [0; 4];
        stream.read_exact(&mut len)?;

        Ok(Chunk {
            pos,
            id: ChunkId(fourcc),
            len: u32::from_le_bytes(len),
        })
    }

    /// Reads the entirety of the contents of a chunk.
    pub fn read_to<T>(&self, stream: &mut T, buf: &mut [u8]) -> std::io::Result<()>
    where
        T: Read + Seek,
    {
        stream.seek(SeekFrom::Start(self.content_offset()))?;

        stream.read_exact(buf)?;

        Ok(())
    }

    pub fn read_contents<'a, T>(
        &self,
        stream: &'a mut ScratchReader<T>,
    ) -> std::io::Result<&'a [u8]>
    where
        T: Read + Seek,
    {
        let ScratchReader { buff, io } = stream;

        io.seek(SeekFrom::Start(self.content_offset()))?;

        // The length can be wrong, so don't allocate it before the file is read.
        buff.clear();
        let read = io.by_ref().take(self.len as u64).read_to_end(buff)?;
        if read != self.len as usize {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }

        Ok(buff)
    }

    /// Returns an iterator over the children of the chunk.
    pub fn iter(&self) -> Iter {
        Iter {
            cur: self.pos + 12,
            end: self.pos + 4 + (self.len as u64),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn child_ids(children: &[u8]) -> Vec<ChunkId> {
        let mut file = b"RIFF".to_vec();
        file.extend((children.len() as u32 + 4).to_le_bytes());
        file.extend(b"sfbk");
        file.extend(children);

        let mut file = Cursor::new(file);
        let mut iter = Chunk::read(&mut file, 0).unwrap().iter();
        std::iter::from_fn(|| iter.next(&mut file))
            .map(|chunk| chunk.unwrap().id())
            .collect()
    }

    #[test]
    fn odd_chunks_with_and_without_padding() {
        let ids = [ChunkId::smpl, ChunkId::sm24];
        assert_eq!(child_ids(b"smpl\x03\0\0\0abc\0sm24\0\0\0\0"), ids);
        assert_eq!(child_ids(b"smpl\x03\0\0\0abcsm24\0\0\0\0"), ids);
        assert_eq!(child_ids(b"smpl\x03\0\0\0abcXsm24\0\0\0\0"), ids);
        assert_eq!(child_ids(b"smpl\x03\0\0\0abc\0"), ids[..1]);
        assert_eq!(child_ids(b"smpl\x03\0\0\0abc"), ids[..1]);

        // The length has the padding, and the file ends before it.
        let mut file = Cursor::new(b"RIFF\x10\0\0\0sfbksmpl\x03\0\0\0abc");
        let mut iter = Chunk::read(&mut file, 0).unwrap().iter();
        assert_eq!(iter.next(&mut file).unwrap().unwrap().id(), ChunkId::smpl);
        assert!(iter.next(&mut file).is_none());
    }
}
