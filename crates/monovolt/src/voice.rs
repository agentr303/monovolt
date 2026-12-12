//! The synth: OpenRB-338's bass voice ([`Tb303`]) alone, played from MIDI notes, rendered at the
//! engine's 44.1 kHz in 64-frame blocks. The voice's pattern sequencer is never stepped.

use orb_engine::frame::{BLOCK, Block, BlockContext, ChannelDevice, SongDevice};
use orb_engine::tables::Tables;
use orb_engine::tb303::{self, Tb303};

/// The voice's 7-bit controls, as the parameters set them before each block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Controls {
    pub tune: u8,
    pub cutoff: u8,
    pub resonance: u8,
    pub env_mod: u8,
    pub decay: u8,
    pub accent: u8,
    pub square: bool,
    pub vintage: bool,
}

impl Default for Controls {
    /// The voice's own defaults (`tb303::DEFAULT_PARAMS`), the modern model.
    fn default() -> Self {
        let p = tb303::DEFAULT_PARAMS;
        Controls {
            tune: p[tb303::TUNE],
            cutoff: p[tb303::CUTOFF],
            resonance: p[tb303::RESONANCE],
            env_mod: p[tb303::ENVMOD],
            decay: p[tb303::DECAY],
            accent: p[tb303::ACCENT],
            square: p[tb303::WAVEFORM] != 0,
            vintage: false,
        }
    }
}

/// One synth: the voice, the tables it reads and the block being played out.
pub struct Synth {
    tb: Box<Tb303>,
    tables: Box<Tables>,
    block: Block,
    /// The next frame of `block` to play; `BLOCK` when a new block is needed.
    at: usize,
    /// The gain from the voice's output to a float sample at the original's default mix
    /// (channel level 100, centred, master 100): 0 dB of the volume.
    unity: f32,
}

impl Default for Synth {
    fn default() -> Self {
        Self::new()
    }
}

impl Synth {
    /// A silent synth. Allocates (the tables): call it off the audio thread.
    pub fn new() -> Synth {
        let tables = Box::new(Tables::new());
        // the mixer's centred pan gain (both sides T[level]) times the master's 2 * T[master]:
        // about 0.2, which brings a loud accent (the voice peaks near 4.6) just under full scale
        let t = &tables.level;
        let unity = (t[100] as f64 * 2.0 * t[100] as f64) as f32;
        Synth {
            tb: Box::new(Tb303::new()),
            tables,
            block: [0.0; BLOCK],
            at: BLOCK,
            unity,
        }
    }

    /// A note starts. Velocity 100 and up is accented; a note while another is held slides.
    pub fn note_on(&mut self, note: u8, velocity: u8) {
        if velocity == 0 {
            self.tb.key_off(note);
        } else {
            self.tb.key_on(note, velocity);
        }
    }

    pub fn note_off(&mut self, note: u8) {
        self.tb.key_off(note);
    }

    /// Every held note let go (MIDI all notes off); the release still sounds.
    pub fn all_notes_off(&mut self) {
        self.tb.silence();
    }

    /// The voice back to its state at construction (no notes, filters and envelopes at rest),
    /// without allocating.
    pub fn reset(&mut self) {
        self.tb.reset();
        self.block = [0.0; BLOCK];
        self.at = BLOCK;
    }

    /// The controls, applied from the next block on.
    pub fn set_controls(&mut self, c: &Controls) {
        let tb = &mut *self.tb;
        tb.set_param(tb303::TUNE as u8, c.tune.min(127));
        tb.set_param(tb303::CUTOFF as u8, c.cutoff.min(127));
        tb.set_param(tb303::RESONANCE as u8, c.resonance.min(127));
        tb.set_param(tb303::ENVMOD as u8, c.env_mod.min(127));
        tb.set_param(tb303::DECAY as u8, c.decay.min(127));
        tb.set_param(tb303::ACCENT as u8, c.accent.min(127));
        tb.set_param(tb303::WAVEFORM as u8, c.square as u8);
        tb.set_sound_model(c.vintage);
    }

    /// Whether the next [`Synth::next_sample`] renders a new block: the moment events and controls
    /// take effect.
    pub fn block_due(&self) -> bool {
        self.at == BLOCK
    }

    /// The next 44.1 kHz frame, at 0 dB.
    pub fn next_sample(&mut self) -> f32 {
        if self.at == BLOCK {
            let ctx = BlockContext {
                tables: &self.tables,
                meter_index: 0,
                tempo: 120_000,
                tick: 0,
                stack_word: None,
            };
            self.tb.process(&mut self.block, &ctx);
            self.at = 0;
        }
        let s = self.block[self.at];
        self.at += 1;
        s * self.unity
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(s: &mut Synth, n: usize) -> Vec<f32> {
        (0..n).map(|_| s.next_sample()).collect()
    }

    fn peak(x: &[f32]) -> f32 {
        x.iter().fold(0.0f32, |m, v| m.max(v.abs()))
    }

    #[test]
    fn silent_until_a_note() {
        let mut s = Synth::new();
        assert!(peak(&render(&mut s, 4410)) < 1e-4);
    }

    #[test]
    fn a_note_sounds_and_its_release_dies_away() {
        for vintage in [false, true] {
            for square in [false, true] {
                let mut s = Synth::new();
                s.set_controls(&Controls {
                    cutoff: 64,
                    square,
                    vintage,
                    ..Controls::default()
                });
                s.note_on(36, 90);
                let on = render(&mut s, 22050);
                let p = peak(&on);
                assert!(
                    p > 0.05 && p < 2.0,
                    "peak {p} vintage {vintage} square {square}"
                );
                assert!(on.iter().all(|v| v.is_finite()));
                s.note_off(36);
                let off = render(&mut s, 44100);
                assert!(peak(&off[40000..]) < 1e-3, "tail vintage {vintage}");
            }
        }
    }

    #[test]
    fn accent_is_louder() {
        let level = |vel| {
            let mut s = Synth::new();
            s.set_controls(&Controls {
                cutoff: 64,
                accent: 127,
                ..Controls::default()
            });
            s.note_on(36, vel);
            peak(&render(&mut s, 4410))
        };
        assert!(level(127) > level(64) * 1.1);
    }

    #[test]
    fn a_held_note_slides_to_the_next() {
        // legato: no new attack, the envelope keeps decaying
        let mut s = Synth::new();
        s.set_controls(&Controls {
            cutoff: 64,
            env_mod: 127,
            ..Controls::default()
        });
        s.note_on(36, 90);
        render(&mut s, 22050);
        s.note_on(48, 90);
        let after = render(&mut s, 4410);
        assert!(peak(&after) > 0.01, "the gate stays open");
        // the release of the newer note slides back to the older one, still held
        s.note_off(48);
        assert!(peak(&render(&mut s, 4410)) > 0.01);
    }
}
