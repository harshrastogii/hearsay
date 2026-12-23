//! Mono 16-bit WAV files that stay readable while they are being written.
//!
//! The header is rewritten with the current length every second, so if the app
//! or computer stops mid-recording the file still opens, minus the last moment.

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

const HEADER: u64 = 44;
/// A WAV's length fields are 32-bit. That's about 12 hours at 48 kHz.
const MAX_DATA: u64 = u32::MAX as u64 - HEADER - 1024;

fn header(rate: u32, data: u64) -> [u8; HEADER as usize] {
    let data = data.min(MAX_DATA) as u32;
    let mut h = [0u8; HEADER as usize];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&(data + 36).to_le_bytes());
    h[8..16].copy_from_slice(b"WAVEfmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
    h[22..24].copy_from_slice(&1u16.to_le_bytes()); // mono
    h[24..28].copy_from_slice(&rate.to_le_bytes());
    h[28..32].copy_from_slice(&(rate * 2).to_le_bytes());
    h[32..34].copy_from_slice(&2u16.to_le_bytes());
    h[34..36].copy_from_slice(&16u16.to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&data.to_le_bytes());
    h
}

pub struct Writer {
    file: BufWriter<File>,
    rate: u32,
    data: u64,
}

impl Writer {
    pub fn create(path: &Path, rate: u32) -> std::io::Result<Self> {
        let mut file = BufWriter::with_capacity(64 * 1024, File::create(path)?);
        file.write_all(&header(rate, 0))?;
        Ok(Self { file, rate, data: 0 })
    }

    /// Append samples in -1.0..=1.0.
    pub fn write(&mut self, samples: &[f32]) -> std::io::Result<()> {
        if self.data + samples.len() as u64 * 2 > MAX_DATA {
            return Err(std::io::Error::other("The recording reached the longest length a WAV file can hold."));
        }
        for s in samples {
            let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
            self.file.write_all(&v.to_le_bytes())?;
            self.data += 2;
        }
        Ok(())
    }

    /// Make everything written so far readable from disk.
    pub fn checkpoint(&mut self) -> std::io::Result<()> {
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&header(self.rate, self.data))?;
        self.file.seek(SeekFrom::Start(HEADER + self.data))?;
        self.file.flush()
    }

    pub fn finish(mut self) -> std::io::Result<()> {
        self.checkpoint()?;
        self.file.get_ref().sync_all()
    }

    pub fn seconds(&self) -> f64 {
        (self.data / 2) as f64 / self.rate as f64
    }
}

/// Correct the header of a file whose recording was cut off. Returns its length in seconds.
pub fn repair(path: &Path) -> std::io::Result<f64> {
    let mut f = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    let len = f.metadata()?.len();
    let bad = || std::io::Error::other("not a recording");
    if len < HEADER {
        return Err(bad());
    }
    let mut h = [0u8; HEADER as usize];
    f.read_exact(&mut h)?;
    if &h[0..4] != b"RIFF" || &h[36..40] != b"data" {
        return Err(bad());
    }
    let rate = u32::from_le_bytes(h[24..28].try_into().unwrap());
    if rate == 0 {
        return Err(bad());
    }
    let data = (len - HEADER) & !1;
    f.seek(SeekFrom::Start(0))?;
    f.write_all(&header(rate, data))?;
    f.sync_all()?;
    Ok((data / 2) as f64 / rate as f64)
}

pub struct Reader {
    file: BufReader<File>,
    pub rate: u32,
    /// Samples in the file.
    pub len: u64,
    left: u64,
}

impl Reader {
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut file = BufReader::with_capacity(256 * 1024, File::open(path).map_err(|e| format!("Can't open the recording: {e}"))?);
        let mut h = [0u8; HEADER as usize];
        file.read_exact(&mut h).map_err(|_| "The recording is empty.")?;
        if &h[0..4] != b"RIFF" || &h[36..40] != b"data" || h[22] != 1 || h[34] != 16 {
            return Err("That isn't a Saymoth recording.".into());
        }
        let rate = u32::from_le_bytes(h[24..28].try_into().unwrap()).max(1);
        let len = u32::from_le_bytes(h[40..44].try_into().unwrap()) as u64 / 2;
        Ok(Self { file, rate, len, left: len })
    }

    pub fn seconds(&self) -> f64 {
        self.len as f64 / self.rate as f64
    }

    /// Fill `out` with up to `n` samples in -1.0..=1.0. Empty at the end.
    pub fn read(&mut self, n: usize, out: &mut Vec<f32>) -> Result<(), String> {
        out.clear();
        let n = (n as u64).min(self.left) as usize;
        let mut raw = vec![0u8; n * 2];
        self.file.read_exact(&mut raw).map_err(|e| format!("Can't read the recording: {e}"))?;
        self.left -= n as u64;
        out.extend(raw.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0));
        Ok(())
    }
}

/// The loudest sample in each of `bars` equal slices, for drawing a waveform.
pub fn peaks(path: &Path, bars: usize) -> Result<Vec<f32>, String> {
    let mut r = Reader::open(path)?;
    let total = r.len.max(1);
    let mut out = vec![0f32; bars.clamp(1, 4000)];
    let (mut buf, mut i) = (Vec::new(), 0u64);
    loop {
        r.read(65536, &mut buf)?;
        if buf.is_empty() {
            return Ok(out);
        }
        for s in &buf {
            let b = (i * out.len() as u64 / total) as usize;
            out[b] = out[b].max(s.abs());
            i += 1;
        }
    }
}
