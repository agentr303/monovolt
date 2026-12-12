//! The resampler from the voice's 44.1 kHz to the host's rate: the windowed-sinc interpolator
//! of OpenRB-338's plugin (`crates/orb-plugin/src/resample.rs`), for one channel of floats.
//!
//! Host frame `j` is the voice's signal at `x = j * 44100 / rate - delay`, kept as an exact
//! rational, from the `2W` frames around it, weighted by a Blackman-Harris windowed sinc whose
//! cutoff is 0.94 of the lower Nyquist frequency. `delay = 64 + W` voice frames, which the plugin
//! reports as its latency.

use orb_engine::frame::BLOCK;

/// The voice's rate.
pub const ENGINE_RATE: u32 = 44_100;

/// The kernel's half width in voice frames when the host rate is at least 44.1 kHz.
const HALF: usize = 32;

/// The phases precomputed at most (more distinct phases are computed per frame).
const MAX_TABLE_PHASES: u64 = 4096;

/// The cutoff, a fraction of the lower Nyquist frequency.
const CUTOFF: f64 = 0.94;

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// The weights of phase `p / den` for a kernel of half width `half`: tap `i` is frame
/// `base - half + 1 + i`.
fn weights(den: u64, half: usize, cutoff: f64, p: u64, w: &mut [f64]) {
    let frac = p as f64 / den as f64;
    let half = half as f64;
    let mut sum = 0.0;
    for (i, x) in w.iter_mut().enumerate() {
        let d = (i as f64 - half + 1.0) - frac;
        let t = d / half;
        let win = if t.abs() >= 1.0 {
            0.0
        } else {
            let a = std::f64::consts::PI * t;
            0.35875 + 0.48829 * a.cos() + 0.14128 * (2.0 * a).cos() + 0.01168 * (3.0 * a).cos()
        };
        let s = if d == 0.0 {
            1.0
        } else {
            let a = std::f64::consts::PI * cutoff * d;
            a.sin() / a
        };
        *x = cutoff * s * win;
        sum += *x;
    }
    for x in w.iter_mut() {
        *x /= sum;
    }
}

/// The resampler's state for one host rate.
pub struct Resampler {
    num: u64,
    den: u64,
    half: usize,
    delay: i64,
    cutoff: f64,
    table: Option<Box<[f64]>>,
    scratch: Box<[f64]>,
    pos: i64,
    rem: u64,
    ring: Box<[f32]>,
    mask: usize,
    next: i64,
}

impl Resampler {
    /// A resampler from 44.1 kHz to `rate`. Allocates: call it off the audio thread.
    pub fn new(rate: u32) -> Resampler {
        let rate = rate.max(1) as u64;
        let g = gcd(ENGINE_RATE as u64, rate);
        let (num, den) = (ENGINE_RATE as u64 / g, rate / g);
        let ratio = num as f64 / den as f64;
        let scale = if ratio > 1.0 { 1.0 / ratio } else { 1.0 };
        let half = (HALF as f64 / scale).ceil() as usize;
        let cutoff = CUTOFF * scale;
        let cap = (2 * half + 4 * BLOCK).next_power_of_two();
        let mut r = Resampler {
            num,
            den,
            half,
            delay: (BLOCK + half) as i64,
            cutoff,
            table: None,
            scratch: vec![0.0; 2 * half].into_boxed_slice(),
            pos: 0,
            rem: 0,
            ring: vec![0.0; cap].into_boxed_slice(),
            mask: cap - 1,
            next: 0,
        };
        if den <= MAX_TABLE_PHASES {
            let mut t = vec![0.0; den as usize * 2 * half];
            for (p, w) in t.chunks_mut(2 * half).enumerate() {
                weights(den, half, cutoff, p as u64, w);
            }
            r.table = Some(t.into_boxed_slice());
        }
        r
    }

    /// Silence in, the position back to the start; no allocation.
    pub fn reset(&mut self) {
        self.ring.fill(0.0);
        self.pos = 0;
        self.rem = 0;
        self.next = 0;
    }

    /// The delay in host frames, rounded up: the plugin's latency.
    pub fn latency(&self) -> u32 {
        (self.delay as u64 * self.den).div_ceil(self.num) as u32
    }

    /// The next host frame, pulling voice frames from `source` as they are needed.
    pub fn next(&mut self, mut source: impl FnMut() -> f32) -> f32 {
        let needs = self.pos - self.delay + self.half as i64;
        while self.next <= needs {
            self.ring[self.next as usize & self.mask] = source();
            self.next += 1;
        }
        let first = self.pos - self.delay - self.half as i64 + 1;
        let n = 2 * self.half;
        let w: &[f64] = match &self.table {
            Some(t) => {
                let p = self.rem as usize;
                &t[p * n..(p + 1) * n]
            }
            None => {
                weights(
                    self.den,
                    self.half,
                    self.cutoff,
                    self.rem,
                    &mut self.scratch,
                );
                &self.scratch
            }
        };
        let mut s = 0.0f64;
        for (i, &k) in w.iter().enumerate() {
            let f = (first + i as i64) as usize & self.mask;
            s += k * self.ring[f] as f64;
        }
        self.rem += self.num;
        self.pos += (self.rem / self.den) as i64;
        self.rem %= self.den;
        s as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latency_is_rounded_up() {
        assert_eq!(Resampler::new(48_000).latency(), 105);
        assert_eq!(Resampler::new(96_000).latency(), 209);
    }

    #[test]
    fn a_sine_comes_out_delayed_by_the_latency() {
        let mut r = Resampler::new(48_000);
        let mut k = 0u64;
        let mut sine = || {
            let v = (2.0 * std::f64::consts::PI * k as f64 / 100.0).sin() as f32;
            k += 1;
            v
        };
        let out: Vec<f32> = (0..4000).map(|_| r.next(&mut sine)).collect();
        let d = r.delay as f64 * 48_000.0 / 44_100.0;
        for (j, &o) in out.iter().enumerate().skip(500) {
            let t = (j as f64 - d) * 44_100.0 / 48_000.0;
            let want = (2.0 * std::f64::consts::PI * t / 100.0).sin();
            assert!((o as f64 - want).abs() < 2e-4, "frame {j}");
        }
    }
}
