use std::{
    io::{self, Read, Seek, SeekFrom},
    sync::Arc,
};

use soundfont::raw::SampleChunk;

/// The sample points, and [`SampleData::PADDING`] zeros after them.
#[derive(Debug, Clone)]
pub(crate) struct SampleData(Arc<[i16]>);

impl SampleData {
    /// The interpolation reads up to five points after the first one of a sample
    /// or a loop, also when the data ends before that.
    const PADDING: usize = 8;

    #[cfg_attr(not(feature = "sf3"), allow(dead_code))]
    pub fn new(mut data: Vec<i16>) -> Self {
        data.resize(data.len() + Self::PADDING, 0);
        Self(data.into())
    }

    /// The number of sample points, without the padding.
    pub fn points(&self) -> usize {
        self.0.len() - Self::PADDING
    }

    pub fn load<F: Read + Seek>(file: &mut F, smpl: &SampleChunk) -> io::Result<Self> {
        let sample_pos = smpl.offset;
        let sample_size = smpl.len as usize;
        // The size is odd in some SF3 files, whose last stream needs that byte too
        let sample_count = sample_size.div_ceil(2);

        // The length can be wrong, so don't allocate more than the file holds.
        let file_len = file.seek(SeekFrom::End(0))?;
        if sample_pos + sample_size as u64 > file_len {
            log::error!("The sample data ends after the end of the file");
            return Err(io::ErrorKind::UnexpectedEof.into());
        }

        if let Err(err) = file.seek(SeekFrom::Start(sample_pos)) {
            log::error!("Failed to seek position in data file: {err}");
            return Err(err);
        }

        let mut data = vec![0i16; sample_count + Self::PADDING];

        {
            let byte_slice = crate::unsafe_stuff::slice_i16_to_u8_mut(&mut data);

            if let Err(err) = file.read_exact(&mut byte_slice[..sample_size]) {
                log::error!("Failed to read sample data: {err}");
                return Err(err);
            }
        }

        // Sample is in LittleEndian so if we are on BigEndian flip the bits around?
        // TODO: Not sure if this is working as expected, gotta test this in a VM
        if cfg!(target_endian = "big") {
            for n in data.iter_mut() {
                *n = n.to_le();
            }
        }

        Ok(Self(data.into()))
    }

    #[cfg_attr(not(feature = "sf3"), allow(dead_code))]
    pub fn as_byte_slice(&self) -> &[u8] {
        crate::unsafe_stuff::slice_i16_to_u8(&self.0[..self.points()])
    }
}

impl std::ops::Deref for SampleData {
    type Target = [i16];

    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
