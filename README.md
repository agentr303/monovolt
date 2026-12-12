# MonoVolt

A monophonic acid bass synth as a VST3 and CLAP instrument plugin.

![The MonoVolt panel](docs/img/monovolt.png)

MonoVolt is a fork of [OpenRB-338](https://github.com/pingw33n/OpenRB-338) that ships only its
bass voice: no pattern sequencer, no drum machines, no effects, no mixer. The plugin is
`crates/monovolt`; the voice is `crates/orb-engine/src/tb303.rs`, unchanged. The rest of the
OpenRB-338 tree is kept as it was so engine fixes can be merged from upstream
(`README-OpenRB-338.md` is the original README).

## Playing it

- MIDI notes play the voice, last note priority. A note played while another is held **slides**
  to it, without a new attack; letting it go slides back to the note still held.
- Velocity 100 and up is **accented**.
- The note C2 (MIDI 36) plays the voice's C at Tune 0.

## Parameters

| Parameter | Range | Default |
|---|---|---|
| Tune | -12 to +12 semitones | 0 |
| Cutoff | 0-100 % | 16 % |
| Resonance | 0-100 % | 71 % |
| Env Mod | 0-100 % | 16 % |
| Decay | 0-100 % | 79 % |
| Accent | 0-100 % | 50 % |
| Waveform | Saw / Square | Saw |
| Model | Modern / Vintage | Modern |
| Volume | -60 to +6 dB | 0 dB |

The voice works in 7-bit steps (128 per knob). **Model** picks between the voice's two engines:
Modern updates its controls every 64 samples with interpolated filter coefficients, Vintage every 4
samples from one resonance row.

The panel shows every control: drag a knob up or down (Shift for fine steps), turn it with the
mouse wheel, double-click it for its default. Every move goes through the host, so it records
automation and a host's "learn" sees the control move.

The voice runs at 44.1 kHz; at other host rates its output is resampled, and the plugin reports
the resampler's delay (105 samples at 48 kHz) as its latency.

## Building

Rust (the toolchain in `rust-toolchain.toml`):

```sh
cargo test -p monovolt
cargo xtask bundle monovolt --release
```

The bundles land in `target/bundled/` (`MonoVolt.vst3`, `MonoVolt.clap`). On Windows,
`scripts/package-monovolt-installer.sh` builds `dist/x86_64-pc-windows-msvc/MonoVolt-<version>-x64-setup.exe`,
an installer of both into the common plugin folders (it needs NSIS).

The panel without a host, and the screenshot above:

```sh
cargo run --release -p monovolt --example preview -- --zoom 2 --set cutoff=0.42 \
  --set resonance=0.78 --set env_mod=0.55 --set decay=0.6 --set accent=0.7 \
  --set waveform=square --screenshot docs/img/monovolt.png
```

## License

MonoVolt is free software under the [GNU General Public License v3.0](LICENSE) (GPL-3.0-only), as
OpenRB-338 is. Anyone who receives the plugin must be able to get its full source under the same
licence. Copyright (C) 2026 the OpenRB-338 authors and the MonoVolt authors.

MonoVolt is not affiliated with or endorsed by Reason Studios (formerly Propellerhead Software) or
Roland. ReBirth RB-338 is a trademark of Reason Studios; TB-303 is a trademark of Roland.
