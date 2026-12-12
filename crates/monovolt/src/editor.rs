//! The knob panel: the nine parameters as knobs and switches, drawn with egui in the host's window.
//!
//! A knob turns by a vertical drag (Shift for fine steps) or the mouse wheel; a double-click puts
//! it back to its default. Every change goes through the host as one gesture, so the host records
//! automation and a plugin host's "learn" sees the control move. The panel repaints when a
//! parameter changes from anywhere ([`crate::MonoVoltParams`]'s callbacks).

use std::sync::Arc;

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2, pos2, vec2};
use nice_plug::context::gui::GuiContext;
use nice_plug::prelude::*;
use nice_plug_egui::{
    EguiEditor, EguiEditorState, EguiNiceSettings, Frame, NiceEguiApp, RepaintNotifier,
    create_egui_editor,
};

use crate::{Model, MonoVoltParams, Waveform};

/// The panel's size in logical pixels.
pub const WIDTH: f32 = 700.0;
pub const HEIGHT: f32 = 172.0;

const BG: Color32 = Color32::from_rgb(0x17, 0x17, 0x19);
const PLATE: Color32 = Color32::from_rgb(0x21, 0x21, 0x24);
const BODY: Color32 = Color32::from_rgb(0x30, 0x30, 0x34);
const TRACK: Color32 = Color32::from_rgb(0x0E, 0x0E, 0x10);
const ACCENT: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x1E);
const LABEL: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA0);
const VALUE: Color32 = Color32::from_rgb(0xE8, 0xE8, 0xEC);
const POINTER: Color32 = Color32::from_rgb(0xD0, 0xD0, 0xD4);

/// A knob's sweep: from 7:30 to 4:30, clockwise.
const START: f32 = std::f32::consts::PI * 0.75;
const SWEEP: f32 = std::f32::consts::PI * 1.5;

pub fn create(params: Arc<MonoVoltParams>, notifier: RepaintNotifier) -> Option<EguiEditor<Panel>> {
    let state = EguiEditorState::from_size(
        nice_plug::editor::dpi::Size::Logical(nice_plug::editor::dpi::LogicalSize::new(
            WIDTH as f64,
            HEIGHT as f64,
        )),
        1.0,
    );
    let settings = EguiNiceSettings::new().with_tile(crate::NAME);
    create_egui_editor(state, notifier, settings, Panel { params, gui: None })
}

pub struct Panel {
    params: Arc<MonoVoltParams>,
    gui: Option<GuiContext>,
}

impl NiceEguiApp for Panel {
    fn build(
        &mut self,
        _egui_ctx: egui::Context,
        gui: GuiContext,
        _frame: &mut Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        self.gui = Some(gui);
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        let Some(gui) = &self.gui else {
            return;
        };
        draw(ui, &gui.param_setter(), &self.params);
    }
}

/// The whole panel in `ui`'s rectangle (the editor's, and `examples/preview.rs`'s for screenshots).
pub fn draw(ui: &mut egui::Ui, setter: &ParamSetter, p: &MonoVoltParams) {
    let full = ui.max_rect();
    let painter = ui.painter().clone();
    painter.rect_filled(full, 0.0, BG);

    // the title bar
    painter.text(
        pos2(full.left() + 18.0, full.top() + 20.0),
        Align2::LEFT_CENTER,
        "MONOVOLT",
        FontId::proportional(17.0),
        ACCENT,
    );
    painter.text(
        pos2(full.left() + 118.0, full.top() + 21.0),
        Align2::LEFT_CENTER,
        "mono bass synth",
        FontId::proportional(11.0),
        LABEL,
    );

    // the plate under the controls
    let plate = Rect::from_min_max(
        pos2(full.left() + 10.0, full.top() + 40.0),
        pos2(full.right() - 10.0, full.bottom() - 10.0),
    );
    painter.rect_filled(plate, 8.0, PLATE);

    let row_top = plate.top() + 10.0;
    let mut x = plate.left() + 6.0;
    let step = 72.0;
    let put = |ui: &mut egui::Ui, x: &mut f32, f: &dyn Fn(&mut egui::Ui, Rect)| {
        let r = Rect::from_min_size(pos2(*x, row_top), vec2(step, plate.height() - 20.0));
        f(ui, r);
        *x += step;
    };
    put(ui, &mut x, &|ui, r| {
        knob(ui, r, setter, &p.tune, "TUNE", true)
    });
    put(ui, &mut x, &|ui, r| {
        knob(ui, r, setter, &p.cutoff, "CUTOFF", false)
    });
    put(ui, &mut x, &|ui, r| {
        knob(ui, r, setter, &p.resonance, "RESONANCE", false)
    });
    put(ui, &mut x, &|ui, r| {
        knob(ui, r, setter, &p.env_mod, "ENV MOD", false)
    });
    put(ui, &mut x, &|ui, r| {
        knob(ui, r, setter, &p.decay, "DECAY", false)
    });
    put(ui, &mut x, &|ui, r| {
        knob(ui, r, setter, &p.accent, "ACCENT", false)
    });

    // the two switches, stacked
    let sw = Rect::from_min_size(
        pos2(x + 8.0, row_top + 2.0),
        vec2(120.0, plate.height() - 24.0),
    );
    let half = sw.height() / 2.0;
    switch(
        ui,
        Rect::from_min_size(sw.min, vec2(sw.width(), half)),
        setter,
        &p.waveform,
        "WAVEFORM",
        [("SAW", Waveform::Saw), ("SQUARE", Waveform::Square)],
    );
    switch(
        ui,
        Rect::from_min_size(pos2(sw.left(), sw.top() + half), vec2(sw.width(), half)),
        setter,
        &p.model,
        "MODEL",
        [("MODERN", Model::Modern), ("VINTAGE", Model::Vintage)],
    );

    let vol = Rect::from_min_size(
        pos2(plate.right() - step - 10.0, row_top),
        vec2(step, plate.height() - 20.0),
    );
    knob(ui, vol, setter, &p.volume, "VOLUME", false);
}

/// A point on a circle at `angle` (radians, clockwise from 3 o'clock on screen).
fn at(c: Pos2, r: f32, angle: f32) -> Pos2 {
    pos2(c.x + r * angle.cos(), c.y + r * angle.sin())
}

fn arc(c: Pos2, r: f32, from: f32, to: f32) -> Vec<Pos2> {
    let n = (((to - from).abs() / 0.06).ceil() as usize).max(2);
    (0..=n)
        .map(|i| at(c, r, from + (to - from) * i as f32 / n as f32))
        .collect()
}

/// One knob in `r`: its name above, the dial, its value below.
fn knob<P: Param>(
    ui: &mut egui::Ui,
    r: Rect,
    setter: &ParamSetter,
    p: &P,
    name: &str,
    bipolar: bool,
) {
    let id = ui.scope_id().with(name);
    let resp = ui.interact(r, id, Sense::click_and_drag());

    // input: the unsnapped value of a drag lives in egui's memory, so stepped knobs can be
    // turned slowly
    if resp.double_clicked() {
        setter.begin_set_parameter(p);
        setter.set_parameter_normalized(p, p.default_normalized_value());
        setter.end_set_parameter(p);
    } else if resp.drag_started() {
        setter.begin_set_parameter(p);
        ui.data_mut(|d| d.insert_temp(id, p.unmodulated_normalized_value()));
    } else if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let per_px = if fine { 0.0008 } else { 0.005 };
        let mut v: f32 = ui
            .data(|d| d.get_temp(id))
            .unwrap_or(p.unmodulated_normalized_value());
        v = (v - resp.drag_delta().y * per_px).clamp(0.0, 1.0);
        ui.data_mut(|d| d.insert_temp(id, v));
        setter.set_parameter_normalized(p, v);
    }
    if resp.drag_stopped() {
        setter.end_set_parameter(p);
        ui.data_mut(|d| d.remove::<f32>(id));
    }
    if resp.hovered() && !resp.dragged() {
        // whole wheel notches (a trackpad's small deltas count by their sign)
        let scroll: f32 = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                    _ => None,
                })
                .sum()
        });
        if scroll != 0.0 {
            let step = match p.step_count() {
                Some(n) if n > 0 => 1.0 / n as f32,
                _ => 0.01,
            };
            let v = (p.unmodulated_normalized_value() + step * scroll.signum()).clamp(0.0, 1.0);
            setter.begin_set_parameter(p);
            setter.set_parameter_normalized(p, v);
            setter.end_set_parameter(p);
        }
    }

    // drawing
    let painter = ui.painter();
    painter.text(
        pos2(r.center().x, r.top() + 8.0),
        Align2::CENTER_CENTER,
        name,
        FontId::proportional(10.5),
        LABEL,
    );
    let c = pos2(r.center().x, r.top() + 50.0);
    let radius = 24.0;
    // While dragging, the knob shows the drag's own value (snapped to the parameter's steps), not
    // the parameter's: a VST3 host that is processing audio gets the edit through performEdit and
    // only passes it back into the plugin at its next process call, so the parameter lags the
    // mouse by a buffer plus the repaint notifier's poll and the window's redraw timer.
    let raw: Option<f32> = ui.data(|d| d.get_temp(id));
    let v = match raw.filter(|_| resp.dragged()) {
        Some(raw) => p.preview_normalized(p.preview_plain(raw)),
        None => p.modulated_normalized_value(),
    };
    painter.add(Shape::line(
        arc(c, radius + 5.0, START, START + SWEEP),
        Stroke::new(3.5, TRACK),
    ));
    let (from, to) = if bipolar {
        (START + SWEEP * 0.5, START + SWEEP * v)
    } else {
        (START, START + SWEEP * v)
    };
    if (to - from).abs() > 0.01 {
        painter.add(Shape::line(
            arc(c, radius + 5.0, from, to),
            Stroke::new(3.5, ACCENT),
        ));
    }
    painter.circle_filled(c, radius, BODY);
    if resp.hovered() || resp.dragged() {
        painter.circle_stroke(c, radius, Stroke::new(1.0, LABEL));
    }
    let angle = START + SWEEP * v;
    painter.line_segment(
        [at(c, radius * 0.3, angle), at(c, radius * 0.85, angle)],
        Stroke::new(2.5, POINTER),
    );
    painter.text(
        pos2(r.center().x, r.top() + 94.0),
        Align2::CENTER_CENTER,
        p.normalized_value_to_string(v, true),
        FontId::monospace(11.0),
        VALUE,
    );
}

/// Two keys for an enum parameter of two values.
fn switch<T: Enum + PartialEq + Copy + Send + Sync + 'static>(
    ui: &mut egui::Ui,
    r: Rect,
    setter: &ParamSetter,
    p: &EnumParam<T>,
    name: &str,
    keys: [(&str, T); 2],
) {
    ui.painter().text(
        pos2(r.left() + 2.0, r.top() + 8.0),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(10.5),
        LABEL,
    );
    let w = (r.width() - 4.0) / 2.0;
    for (i, (label, value)) in keys.into_iter().enumerate() {
        let k = Rect::from_min_size(
            pos2(r.left() + i as f32 * (w + 4.0), r.top() + 18.0),
            vec2(w, 26.0),
        );
        let resp = ui.interact(k, ui.scope_id().with((name, i)), Sense::click());
        if resp.clicked() && p.value() != value {
            setter.begin_set_parameter(p);
            setter.set_parameter(p, value);
            setter.end_set_parameter(p);
        }
        let on = p.value() == value;
        let painter = ui.painter();
        painter.rect_filled(k, 5.0, if on { ACCENT } else { BODY });
        if resp.hovered() && !on {
            painter.rect_filled(k.shrink(1.0), 4.0, Color32::from_rgb(0x3A, 0x3A, 0x3F));
        }
        painter.text(
            k.center() + Vec2::new(0.0, 0.5),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(11.0),
            if on {
                Color32::from_rgb(0x1A, 0x10, 0x05)
            } else {
                VALUE
            },
        );
    }
}
