//! Noise reduction for finished recordings.
//!
//! The original is never touched: this reads it and writes a second file of
//! exactly the same length, so timestamps match and the two can be compared
//! while playing.
//!
//! Chain: rumble filter → RNNoise (a small neural network trained to tell
//! speech from noise) → optional volume evening → limiter.

use super::wav::{Reader, Writer};
use nnnoiseless::DenoiseState;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};
use std::path::Path;

const RATE: u32 = 48_000; // what RNNoise was trained on
const FRAME: usize = DenoiseState::FRAME_SIZE; // 10 ms

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level {
    Off,
    Low,
    Medium,
    High,
}

impl Level {
    pub fn parse(s: &str) -> Result<Self, String> {
        Ok(match s {
            "off" => Self::Off,
            "low" => Self::Low,
            "medium" => Self::Medium,
            "high" => Self::High,
            _ => return Err("Unknown noise reduction level".into()),
        })
    }

    /// How much of the original stays mixed in. Leaving a little room sound
    /// sounds more natural and hides the network's mistakes.
    fn keep(self) -> f32 {
        match self {
            Self::Off => 1.0,
            Self::Low => 0.25,    // about -12 dB of noise
            Self::Medium => 0.08, // about -22 dB
            Self::High => 0.0,
        }
    }
}

/// Second-order high-pass at 80 Hz: desk bumps, traffic and air-con rumble.
struct Rumble {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Rumble {
    fn new() -> Self {
        let w = 2.0 * std::f32::consts::PI * 80.0 / RATE as f32;
        let alpha = w.sin() / (2.0 * std::f32::consts::FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let c = w.cos();
        Self { b: [(1.0 + c) / 2.0 / a0, -(1.0 + c) / a0, (1.0 + c) / 2.0 / a0], a: [-2.0 * c / a0, (1.0 - alpha) / a0], z: [0.0; 2] }
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// Brings quiet and loud speakers to a similar level. It only learns from
/// frames the network thinks are speech, so pauses don't get turned up.
struct Evener {
    loud: f32,
    gain: f32,
}

impl Evener {
    const TARGET: f32 = 0.1; // -20 dBFS
    fn run(&mut self, frame: &mut [f32], speech: f32) {
        let rms = (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt();
        if speech > 0.6 && rms > 1e-4 {
            let k = if rms > self.loud { 0.12 } else { 0.02 };
            self.loud = if self.loud == 0.0 { rms } else { self.loud + k * (rms - self.loud) };
        }
        let want = if self.loud == 0.0 { 1.0 } else { (Self::TARGET / self.loud).clamp(0.3, 6.0) };
        // At most +6 dB or -25 dB a second, so changes aren't heard as pumping.
        let next = want.clamp(self.gain * 0.972, self.gain * 1.007);
        let step = (next - self.gain) / frame.len() as f32;
        for s in frame.iter_mut() {
            self.gain += step;
            *s *= self.gain;
        }
    }
}

fn limit(x: f32) -> f32 {
    const T: f32 = 0.8;
    if x.abs() <= T { x } else { x.signum() * (T + (1.0 - T) * ((x.abs() - T) / (1.0 - T)).tanh()) }
}

struct Chain {
    net: Box<DenoiseState<'static>>,
    rumble: Rumble,
    evener: Option<Evener>,
    keep: f32,
    /// The network's output is one frame behind its input.
    prev: [f32; FRAME],
    first: bool,
}

impl Chain {
    fn new(level: Level, even: bool) -> Self {
        Self {
            net: DenoiseState::new(),
            rumble: Rumble::new(),
            evener: even.then_some(Evener { loud: 0.0, gain: 1.0 }),
            keep: level.keep(),
            prev: [0.0; FRAME],
            first: true,
        }
    }

    /// Returns the cleaned version of the *previous* frame.
    fn frame(&mut self, input: &[f32]) -> Option<[f32; FRAME]> {
        let mut dry = [0.0; FRAME];
        for (d, s) in dry.iter_mut().zip(input) {
            *d = self.rumble.run(*s);
        }
        let scaled: Vec<f32> = dry.iter().map(|s| s * 32768.0).collect();
        let mut out = [0.0; FRAME];
        let speech = self.net.process_frame(&mut out, &scaled);
        for (o, d) in out.iter_mut().zip(&self.prev) {
            *o = *o / 32768.0 * (1.0 - self.keep) + d * self.keep;
        }
        self.prev = dry;
        if std::mem::take(&mut self.first) {
            return None;
        }
        if let Some(e) = &mut self.evener {
            e.run(&mut out, speech);
        }
        out.iter_mut().for_each(|s| *s = limit(*s));
        Some(out)
    }
}

/// Clean `input` into `output`. `progress` gets 0.0..=1.0 and returns false to stop.
pub fn clean(input: &Path, output: &Path, level: Level, even: bool, mut progress: impl FnMut(f64) -> bool) -> Result<(), String> {
    let mut src = Reader::open(input)?;
    let total_out = (src.len as f64 * RATE as f64 / src.rate as f64).round() as u64;
    let mut out = Writer::create(output, RATE).map_err(|e| format!("Can't save the cleaned copy: {e}"))?;
    let mut chain = Chain::new(level, even);
    let mut resampler = if src.rate == RATE {
        None
    } else {
        Some(Fft::<f32>::new(src.rate as usize, RATE as usize, 1024, 1, FixedSync::Input).map_err(|e| e.to_string())?)
    };
    let mut skip = resampler.as_ref().map_or(0, |r| r.output_delay());
    let step = resampler.as_ref().map_or(FRAME * 50, |r| r.input_frames_max());

    let (mut buf, mut pending, mut written) = (Vec::new(), Vec::<f32>::new(), 0u64);
    let mut tick = 0u32;
    while written < total_out {
        src.read(step, &mut buf)?;
        // Past the end, silence pushes the last real samples through.
        buf.resize(step, 0.0);
        match &mut resampler {
            None => pending.extend_from_slice(&buf),
            Some(r) => {
                let view = InterleavedSlice::new(&buf, 1, step).map_err(|e| e.to_string())?;
                let data = r.process(&view, None).map_err(|e| e.to_string())?.take_data();
                let cut = skip.min(data.len());
                skip -= cut;
                pending.extend_from_slice(&data[cut..]);
            }
        }
        let whole = pending.len() / FRAME * FRAME;
        for f in pending[..whole].chunks_exact(FRAME) {
            if let Some(o) = chain.frame(f) {
                let n = (total_out - written).min(FRAME as u64) as usize;
                out.write(&o[..n]).map_err(|e| format!("Can't save the cleaned copy: {e}"))?;
                written += n as u64;
            }
        }
        pending.drain(..whole);
        tick += 1;
        if tick % 8 == 0 && !progress(written as f64 / total_out as f64) {
            return Err("Cancelled.".into());
        }
    }
    out.finish().map_err(|e| format!("Can't save the cleaned copy: {e}"))?;
    progress(1.0);
    Ok(())
}
