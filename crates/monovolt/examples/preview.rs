//! The MonoVolt panel in a window of its own, for looking at it and for screenshots without a
//! host:
//!
//! ```text
//! cargo run --release -p monovolt --example preview -- [--zoom Z] [--set NAME=VALUE]...
//!     [--screenshot OUT.png]
//! ```
//!
//! `--zoom` scales the window and the panel (2 for a sharp image), each `--set` a parameter by its
//! name (tune, cutoff, resonance, env_mod, decay, accent, volume: the normalized value 0..1;
//! waveform saw|square, model modern|vintage). `--screenshot` saves the window after a few
//! frames and quits.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;
use monovolt::editor::{self, HEIGHT, WIDTH};
use monovolt::{Model, MonoVoltParams, Waveform};
use nice_plug::context::gui::GuiContext;
use nice_plug::prelude::*;

/// A host that applies a parameter change at once.
struct Host;

impl GuiContextInner for Host {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }

    unsafe fn raw_begin_set_parameter(&self, _param: ParamPtr) {}

    unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
        unsafe { param._internal_set_normalized_value(normalized) };
    }

    unsafe fn raw_end_set_parameter(&self, _param: ParamPtr) {}

    fn get_state(&self) -> PluginState {
        unimplemented!("not in the preview")
    }

    fn set_state(&self, _state: PluginState) {}

    fn request_restart(&self) {}
}

struct Preview {
    params: Arc<MonoVoltParams>,
    gui: GuiContext,
    shot: Option<PathBuf>,
    shown: u32,
}

impl eframe::App for Preview {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let setter = self.gui.param_setter();
        editor::draw(ui, &setter, &self.params);
        ui.ctx().request_repaint();
        self.shown += 1;
        if self.shown >= 10
            && let Some(path) = self.shot.take()
        {
            ui.ctx()
                .request_screenshot(Box::new(move |image: Arc<egui::ColorImage>| {
                    let [w, h] = image.size;
                    let raw: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                    image::save_buffer(&path, &raw, w as u32, h as u32, image::ColorType::Rgba8)
                        .expect("writing the screenshot");
                    std::process::exit(0);
                }));
        }
    }
}

fn main() -> eframe::Result {
    let params = Arc::new(MonoVoltParams::default());
    let gui = GuiContext::new(Arc::new(Host));
    let (mut zoom, mut shot) = (1.0f32, None);
    let mut it = std::env::args().skip(1);
    while let Some(s) = it.next() {
        match s.as_str() {
            "--zoom" => zoom = it.next().and_then(|v| v.parse().ok()).expect("--zoom Z"),
            "--screenshot" => shot = Some(PathBuf::from(it.next().expect("--screenshot OUT.png"))),
            "--set" => {
                let v = it.next().expect("--set NAME=VALUE");
                let (name, value) = v.split_once('=').expect("--set NAME=VALUE");
                set(&params, &gui, name, value);
            }
            s => panic!("unknown option {s}"),
        }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MonoVolt (preview)")
            .with_inner_size([WIDTH * zoom, HEIGHT * zoom])
            .with_resizable(false),
        ..Default::default()
    };
    eframe::run_native(
        "monovolt preview",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::ThemePreference::Dark);
            cc.egui_ctx.set_zoom_factor(zoom);
            Ok(Box::new(Preview {
                params,
                gui,
                shot,
                shown: 0,
            }))
        }),
    )
}

fn set(p: &MonoVoltParams, gui: &GuiContext, name: &str, value: &str) {
    let s = gui.param_setter();
    let n = || value.parse::<f32>().expect("a normalized value 0..1");
    match name {
        "tune" => s.set_parameter_normalized(&p.tune, n()),
        "cutoff" => s.set_parameter_normalized(&p.cutoff, n()),
        "resonance" => s.set_parameter_normalized(&p.resonance, n()),
        "env_mod" => s.set_parameter_normalized(&p.env_mod, n()),
        "decay" => s.set_parameter_normalized(&p.decay, n()),
        "accent" => s.set_parameter_normalized(&p.accent, n()),
        "volume" => s.set_parameter_normalized(&p.volume, n()),
        "waveform" => s.set_parameter(
            &p.waveform,
            match value {
                "square" => Waveform::Square,
                _ => Waveform::Saw,
            },
        ),
        "model" => s.set_parameter(
            &p.model,
            match value {
                "vintage" => Model::Vintage,
                _ => Model::Modern,
            },
        ),
        _ => panic!("unknown parameter {name}"),
    }
}
