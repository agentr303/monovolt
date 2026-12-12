//! MonoVolt: a monophonic acid bass synth as a VST3 and CLAP instrument.
//!
//! The sound is OpenRB-338's bass voice (`orb_engine::tb303`) alone: no pattern sequencer, no
//! drum machines, no effects, no mixer. MIDI notes play it; a note played while another is held
//! slides to it, and velocity 100 and up is accented.
//!
//! - [`editor`]: the knob panel.
//! - [`voice`]: the voice in 64-frame blocks at 44.1 kHz.
//! - [`resample`]: 44.1 kHz to the host's rate.

pub mod editor;
pub mod resample;
pub mod voice;

use std::num::NonZeroU32;
use std::sync::Arc;

use nice_plug::midi::Key;
use nice_plug::prelude::*;
use nice_plug_egui::RepaintNotifier;

use crate::resample::{ENGINE_RATE, Resampler};
use crate::voice::{Controls, Synth};

/// The plugin's name, permanent after the first release.
pub const NAME: &str = "MonoVolt";
/// The vendor, permanent.
pub const VENDOR: &str = "MonoVolt";
/// The CLAP id, permanent.
pub const CLAP_ID: &str = "com.monovolt.monovolt";
/// The VST3 class id, the GUID 6D4F4E4F-566F-4C74-9B3A-2E1C5A7D0B19, made once (2026-11-20).
/// It never changes: hosts find the plugin in saved projects by it.
pub const VST3_CLASS_ID: [u8; 16] = [
    0x6D, 0x4F, 0x4E, 0x4F, 0x56, 0x6F, 0x4C, 0x74, 0x9B, 0x3A, 0x2E, 0x1C, 0x5A, 0x7D, 0x0B, 0x19,
];

/// The oscillator's waveform.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waveform {
    #[name = "Saw"]
    Saw,
    #[name = "Square"]
    Square,
}

/// The voice's two sound models: control values every 64 frames with interpolated filter
/// coefficients (Modern), or every 4 frames from one resonance row (Vintage).
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    #[name = "Modern"]
    Modern,
    #[name = "Vintage"]
    Vintage,
}

/// A callback that asks the panel to repaint (any thread: an atomic flag).
fn repaint<T>(n: &RepaintNotifier) -> Arc<dyn Fn(T) + Send + Sync> {
    let n = n.clone();
    Arc::new(move |_| n.request_repaint())
}

/// A 0..1 knob shown in percent, with the voice's 7-bit default.
fn knob(name: &str, default_7bit: u8, n: &RepaintNotifier) -> FloatParam {
    FloatParam::new(
        name,
        default_7bit as f32 / 127.0,
        FloatRange::Linear { min: 0.0, max: 1.0 },
    )
    .with_unit(" %")
    .with_value_to_string(formatters::v2s_f32_percentage(0))
    .with_string_to_value(formatters::s2v_f32_percentage())
    .with_callback(repaint(n))
}

/// A knob's 7-bit value.
fn seven(v: f32) -> u8 {
    (v * 127.0).round().clamp(0.0, 127.0) as u8
}

/// The tune byte whose semitones (the voice's tune table, indexed by `byte >> 2`) are `semis`:
/// -12 at index 1, -11..-1 at 2..12, 0 at 13..18 (the knob's centre, 64), 1..12 at 19..30.
pub fn tune_byte(semis: i32) -> u8 {
    let s = semis.clamp(-12, 12);
    let index = match s {
        ..0 => s + 13,
        0 => return 64,
        _ => s + 18,
    };
    (index * 4 + 2) as u8
}

#[derive(Params)]
pub struct MonoVoltParams {
    #[id = "tune"]
    pub tune: IntParam,
    #[id = "cutoff"]
    pub cutoff: FloatParam,
    #[id = "resonance"]
    pub resonance: FloatParam,
    #[id = "envmod"]
    pub env_mod: FloatParam,
    #[id = "decay"]
    pub decay: FloatParam,
    #[id = "accent"]
    pub accent: FloatParam,
    #[id = "waveform"]
    pub waveform: EnumParam<Waveform>,
    #[id = "model"]
    pub model: EnumParam<Model>,
    #[id = "volume"]
    pub volume: FloatParam,
}

impl Default for MonoVoltParams {
    fn default() -> Self {
        Self::new(&RepaintNotifier::new())
    }
}

impl MonoVoltParams {
    /// The parameters at their defaults; each change asks the panel behind `n` to repaint.
    pub fn new(n: &RepaintNotifier) -> Self {
        let d = Controls::default();
        MonoVoltParams {
            tune: IntParam::new("Tune", 0, IntRange::Linear { min: -12, max: 12 })
                .with_unit(" st")
                .with_callback(repaint(n)),
            cutoff: knob("Cutoff", d.cutoff, n),
            resonance: knob("Resonance", d.resonance, n),
            env_mod: knob("Env Mod", d.env_mod, n),
            decay: knob("Decay", d.decay, n),
            accent: knob("Accent", d.accent, n),
            waveform: EnumParam::new("Waveform", Waveform::Saw).with_callback(repaint(n)),
            model: EnumParam::new("Model", Model::Modern).with_callback(repaint(n)),
            volume: FloatParam::new(
                "Volume",
                util::db_to_gain(0.0),
                FloatRange::Skewed {
                    min: util::db_to_gain(-60.0),
                    max: util::db_to_gain(6.0),
                    factor: FloatRange::gain_skew_factor(-60.0, 6.0),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(30.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_gain_to_db(1))
            .with_string_to_value(formatters::s2v_f32_gain_to_db())
            .with_callback(repaint(n)),
        }
    }

    /// The voice's controls now.
    pub fn controls(&self) -> Controls {
        Controls {
            tune: tune_byte(self.tune.value()),
            cutoff: seven(self.cutoff.value()),
            resonance: seven(self.resonance.value()),
            env_mod: seven(self.env_mod.value()),
            decay: seven(self.decay.value()),
            accent: seven(self.accent.value()),
            square: self.waveform.value() == Waveform::Square,
            vintage: self.model.value() == Model::Vintage,
        }
    }
}

/// The process side, made at activation.
struct Core {
    synth: Synth,
    /// `None` at 44.1 kHz.
    resampler: Option<Resampler>,
}

pub struct MonoVolt {
    params: Arc<MonoVoltParams>,
    core: Option<Core>,
    /// The panel's repaint flag, set by the parameters' callbacks.
    repaint: RepaintNotifier,
}

impl Default for MonoVolt {
    fn default() -> Self {
        let repaint = RepaintNotifier::new();
        MonoVolt {
            params: Arc::new(MonoVoltParams::new(&repaint)),
            core: None,
            repaint,
        }
    }
}

/// A 7-bit MIDI velocity of nice-plug's normalized one.
fn velocity(v: f32) -> u8 {
    (v * 127.0).round().clamp(0.0, 127.0) as u8
}

fn apply(synth: &mut Synth, e: &NoteEvent<()>) {
    match *e {
        NoteEvent::NoteOn {
            key: Key::Number(note),
            velocity: v,
            ..
        } => synth.note_on(note, velocity(v)),
        NoteEvent::NoteOff {
            key: Key::Number(note),
            ..
        } => synth.note_off(note),
        _ => {}
    }
}

impl Plugin for MonoVolt {
    const NAME: &'static str = NAME;
    const VENDOR: &'static str = VENDOR;
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    // notes only: MIDI CCs would make VST3 hosts list 2,000+ proxy parameters
    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type Editor = nice_plug_egui::EguiEditor<editor::Panel>;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(self.params.clone(), self.repaint.clone())
    }

    /// The voice (made once: its tables take a moment) and the resampler for the host's rate.
    /// Activation is off the audio thread, so it may allocate.
    fn activate(
        &mut self,
        _layout: &AudioIOLayout,
        config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        let rate = config.sample_rate.round() as u32;
        let resampler = (rate != ENGINE_RATE).then(|| Resampler::new(rate));
        context.set_latency_samples(resampler.as_ref().map_or(0, Resampler::latency));
        let synth = match self.core.take() {
            Some(core) => core.synth,
            None => Synth::new(),
        };
        self.core = Some(Core { synth, resampler });
        true
    }

    /// Silence and a fresh voice state, without allocating (the host may call it on the audio
    /// thread).
    fn reset(&mut self) {
        if let Some(core) = &mut self.core {
            core.synth.reset();
            if let Some(r) = &mut core.resampler {
                r.reset();
            }
        }
        self.params
            .volume
            .smoothed
            .reset(self.params.volume.value());
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let Some(Core { synth, resampler }) = &mut self.core else {
            for ch in buffer.as_slice() {
                ch.fill(0.0);
            }
            return ProcessStatus::Normal;
        };
        // the controls once per call; the voice reads them at its block starts
        let controls = self.params.controls();
        let volume = &self.params.volume.smoothed;
        let mut event = context.next_event();
        for (j, mut frame) in buffer.iter_samples().enumerate() {
            // the events due by this frame reach the voice's next block
            while let Some(e) = event {
                if e.timing() as usize > j {
                    break;
                }
                apply(synth, &e);
                event = context.next_event();
            }
            let mut pull = || {
                if synth.block_due() {
                    synth.set_controls(&controls);
                }
                synth.next_sample()
            };
            let s = match resampler {
                Some(r) => r.next(&mut pull),
                None => pull(),
            } * volume.next();
            for out in frame.iter_mut() {
                *out = s;
            }
        }
        // events past the buffer's end (a host's mistake) still count
        while let Some(e) = event {
            apply(synth, &e);
            event = context.next_event();
        }
        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for MonoVolt {
    const CLAP_ID: &'static str = CLAP_ID;
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Monophonic acid bass synth");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Mono,
    ];
}

impl Vst3Plugin for MonoVolt {
    const VST3_CLASS_ID: [u8; 16] = VST3_CLASS_ID;
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[
        Vst3SubCategory::Instrument,
        Vst3SubCategory::Synth,
        Vst3SubCategory::Mono,
    ];
}

nice_export_clap!(MonoVolt);
nice_export_vst3!(MonoVolt);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tune_bytes_give_their_semitones() {
        // the voice's tune table (tb303.rs `TUNE_TABLE`)
        const TABLE: [i32; 32] = [
            -12, -12, -11, -10, -9, -8, -7, -6, -5, -4, -3, -2, -1, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4,
            5, 6, 7, 8, 9, 10, 11, 12, 12,
        ];
        for s in -12..=12 {
            assert_eq!(TABLE[(tune_byte(s) >> 2) as usize], s, "{s} st");
        }
    }

    #[test]
    fn the_default_controls_are_the_voices() {
        let p = MonoVoltParams::default();
        assert_eq!(p.controls(), Controls::default());
    }
}
