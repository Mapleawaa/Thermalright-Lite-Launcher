//! A timeline of little-endian (`delay_ms`, `byte_count`, JPEG) records.
//! Each panel has its own file. Only the selected panel is loaded.
use crate::{
    Error,
    device::validate_jpeg,
    frames::Frame,
    protocol::{MAX_PAYLOAD, Panel},
};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Duration;

pub const RAM_LIMIT: u64 = 32 * 1024 * 1024;
pub const FILE_LIMIT: u64 = 512 * 1024 * 1024;
pub const FRAME_LIMIT: usize = 3600;
pub fn append(file: &mut File, delay: u32, jpeg: &[u8], panel: Panel) -> Result<(), Error> {
    if jpeg.len() > MAX_PAYLOAD || file.metadata()?.len() + jpeg.len() as u64 + 8 > FILE_LIMIT {
        return Err(Error::ImageTooLarge);
    }
    validate_jpeg(jpeg, panel)?;
    file.write_all(&delay.clamp(1, 120_000).to_le_bytes())?;
    file.write_all(
        &u32::try_from(jpeg.len())
            .map_err(|_| Error::ImageTooLarge)?
            .to_le_bytes(),
    )?;
    file.write_all(jpeg)?;
    Ok(())
}

#[derive(Debug)]
pub struct Clip {
    frames: Vec<Frame>,
    stream: Option<File>,
    offsets: Vec<(u64, usize)>,
    current: Option<usize>,
    buffer: Vec<u8>,
}

impl Clip {
    #[must_use]
    pub fn memory(frames: Vec<Frame>) -> Self {
        Self {
            frames,
            stream: None,
            offsets: vec![],
            current: None,
            buffer: vec![],
        }
    }

    pub fn open(path: &Path, video: bool) -> Result<Self, Error> {
        let mut f = File::open(path)?;
        let size = f.metadata()?.len();
        if size == 0 || size > FILE_LIMIT {
            return Err(Error::ImageTooLarge);
        }
        let disk = video || size > RAM_LIMIT;
        let mut clip = Self::memory(vec![]);
        let mut offset = 0;
        while offset < size {
            if clip.frames.len() >= FRAME_LIMIT {
                return Err(Error::TooManyFrames);
            }
            let mut n = [0; 4];
            f.read_exact(&mut n)?;
            let ms = u32::from_le_bytes(n);
            f.read_exact(&mut n)?;
            let len = u32::from_le_bytes(n) as usize;
            offset += 8;
            if !(1..=120_000).contains(&ms)
                || !(4..=MAX_PAYLOAD).contains(&len)
                || offset + len as u64 > size
            {
                return Err(Error::Config("播放缓存损坏".into()));
            }
            let mut jpeg = vec![];
            if disk {
                clip.offsets.push((offset, len));
                f.seek(SeekFrom::Start(offset + len as u64))?;
            } else {
                jpeg.resize(len, 0);
                f.read_exact(&mut jpeg)?;
            }
            clip.frames.push(Frame {
                jpeg,
                delay: Duration::from_millis(ms.into()),
            });
            offset += len as u64;
        }
        if disk {
            clip.stream = Some(f);
        }
        Ok(clip)
    }

    #[must_use]
    pub fn count(&self) -> usize {
        self.frames.len()
    }
    #[must_use]
    pub fn delay(&self, i: usize) -> Duration {
        self.frames[i].delay
    }
    pub fn data(&mut self, i: usize) -> Result<&[u8], Error> {
        let Some(f) = &mut self.stream else {
            return Ok(&self.frames[i].jpeg);
        };
        if self.current != Some(i) {
            let (offset, len) = self.offsets[i];
            f.seek(SeekFrom::Start(offset))?;
            self.buffer.resize(len, 0);
            f.read_exact(&mut self.buffer)?;
            self.current = Some(i);
        }
        Ok(&self.buffer)
    }
}

#[test]
fn memory_stream_and_truncation() {
    let path = std::env::temp_dir().join(format!("lite-{}.bin", std::process::id()));
    let mut file = File::create(&path).unwrap();
    let jpg = crate::render::encode_jpeg(&image::RgbImage::new(640, 480), 80).unwrap();
    for delay in [50, 100] {
        append(&mut file, delay, &jpg, crate::protocol::PRIMARY).unwrap();
    }
    drop(file);
    for video in [false, true] {
        let mut clip = Clip::open(&path, video).unwrap();
        assert_eq!(clip.stream.is_some(), video);
        assert_eq!(clip.count(), 2);
        assert_eq!(clip.delay(1), Duration::from_millis(100));
        assert_eq!(clip.data(1).unwrap(), jpg);
        assert_eq!(clip.data(0).unwrap(), jpg);
    }
    std::fs::write(&path, [255; 8]).unwrap();
    assert!(Clip::open(&path, false).is_err());
    std::fs::remove_file(path).unwrap();
}
