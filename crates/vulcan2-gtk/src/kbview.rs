//! Tastatur als Umriss wie in Swarm: abgerundete Kappen mit Beschriftung, optional eingefärbt.

use gtk::cairo;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use vulcan2_core::keys::{Key, GRID_H, GRID_W, KEYS};

#[derive(Default)]
pub struct Model {
    /// Tasten, die im aktuellen Modus bearbeitbar sind; `None` = alle
    pub enabled: Option<Vec<&'static str>>,
    pub selected: Option<&'static str>,
    /// Farbe je LED-Nummer (Beleuchtungsseite)
    /// Leuchtfarbe je LED-Nummer, 0..1 mit Helligkeit (Beleuchtungsseite)
    pub colors: Option<Vec<[f32; 3]>>,
    /// abweichende Beschriftung je Taste (z. B. die Belegung)
    pub overrides: HashMap<&'static str, String>,
}

#[derive(Clone)]
pub struct KeyboardView {
    pub area: gtk::DrawingArea,
    pub model: Rc<RefCell<Model>>,
    geom: Rc<Cell<(f64, f64, f64)>>,
}

const PAD: f64 = 14.0;

fn rounded(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -90f64.to_radians(), 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, 90f64.to_radians());
    cr.arc(x + r, y + h - r, r, 90f64.to_radians(), 180f64.to_radians());
    cr.arc(x + r, y + r, r, 180f64.to_radians(), 270f64.to_radians());
    cr.close_path();
}

impl KeyboardView {
    pub fn new() -> KeyboardView {
        let area = gtk::DrawingArea::builder()
            .hexpand(true)
            .vexpand(true)
            .content_height(260)
            .content_width(560)
            .build();
        let model = Rc::new(RefCell::new(Model::default()));
        let geom = Rc::new(Cell::new((1.0, 0.0, 0.0)));
        let (m, g) = (model.clone(), geom.clone());
        area.set_draw_func(move |_, cr, w, h| draw(cr, w as f64, h as f64, &m.borrow(), &g));
        KeyboardView { area, model, geom }
    }

    pub fn redraw(&self) {
        self.area.queue_draw();
    }

    /// Klick auf eine bearbeitbare Taste
    pub fn connect_key<F: Fn(&'static str) + 'static>(&self, f: F) {
        let click = gtk::GestureClick::new();
        let (geom, model) = (self.geom.clone(), self.model.clone());
        click.connect_released(move |_, _, x, y| {
            let (scale, ox, oy) = geom.get();
            let (ux, uy) = ((x - ox) / scale, (y - oy) / scale);
            let hit = KEYS.iter().find(|k| {
                ux >= k.x as f64
                    && ux <= (k.x + k.w) as f64
                    && uy >= k.y as f64
                    && uy <= (k.y + k.h) as f64
            });
            if let Some(k) = hit {
                let enabled = model
                    .borrow()
                    .enabled
                    .as_ref()
                    .is_none_or(|e| e.contains(&k.name));
                if enabled {
                    f(k.name);
                }
            }
        });
        self.area.add_controller(click);
    }
}

fn draw(cr: &cairo::Context, w: f64, h: f64, m: &Model, geom: &Cell<(f64, f64, f64)>) {
    let gw = GRID_W as f64 + 2.0;
    let gh = GRID_H as f64 + 2.0;
    let scale = ((w - 2.0 * PAD) / gw).min((h - 2.0 * PAD) / gh).max(1.0);
    let ox = (w - scale * GRID_W as f64) / 2.0;
    let oy = (h - scale * GRID_H as f64) / 2.0;
    geom.set((scale, ox, oy));

    // Gehäuse
    cr.set_line_width(1.2);
    rounded(
        cr,
        ox - scale,
        oy - scale,
        scale * (gw),
        scale * (gh),
        scale * 1.2,
    );
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
    let _ = cr.stroke();

    // Erst der Schein zwischen den Tasten, dann die Kappen darüber
    if let Some(colors) = &m.colors {
        for k in KEYS {
            if let Some(c) = k.led.and_then(|l| colors.get(l as usize)) {
                draw_glow(cr, k, scale, ox, oy, *c);
            }
        }
    }
    for k in KEYS {
        draw_key(cr, k, scale, ox, oy, m);
    }
}

fn led_of(m: &Model, k: &Key) -> Option<[f32; 3]> {
    m.colors
        .as_ref()
        .and_then(|c| k.led.and_then(|l| c.get(l as usize)).copied())
}

/// Weicher Lichthof: mehrere wachsende, transparente Flächen in LED-Farbe
fn draw_glow(cr: &cairo::Context, k: &Key, s: f64, ox: f64, oy: f64, c: [f32; 3]) {
    let lum = c.iter().cloned().fold(0.0f32, f32::max) as f64;
    if lum < 0.02 {
        return;
    }
    let (x, y, w, h) = (
        ox + k.x as f64 * s,
        oy + k.y as f64 * s,
        k.w as f64 * s,
        k.h as f64 * s,
    );
    for (grow, a) in [(0.55, 0.10), (0.3, 0.16), (0.1, 0.24)] {
        let g = grow * s;
        rounded(cr, x - g, y - g, w + 2.0 * g, h + 2.0 * g, s * 0.9 + g);
        cr.set_source_rgba(c[0] as f64, c[1] as f64, c[2] as f64, a * lum);
        let _ = cr.fill();
    }
}

fn draw_key(cr: &cairo::Context, k: &Key, s: f64, ox: f64, oy: f64, m: &Model) {
    let gap = 0.35;
    let (x, y) = (ox + (k.x as f64 + gap) * s, oy + (k.y as f64 + gap) * s);
    let (kw, kh) = ((k.w as f64 - 2.0 * gap) * s, (k.h as f64 - 2.0 * gap) * s);
    let enabled = m.enabled.as_ref().is_none_or(|e| e.contains(&k.name));
    let selected = m.selected == Some(k.name);
    let alpha = if enabled { 1.0 } else { 0.28 };
    let round =
        if k.name.starts_with("prev") || k.name.starts_with("play") || k.name.starts_with("next") {
            kw.min(kh) / 2.0
        } else {
            s * 0.45
        };

    rounded(cr, x, y, kw, kh, round);
    // Kappen bleiben dunkel wie beim Gerät, das Licht zeigt sich im Schein und in der Beschriftung
    cr.set_source_rgba(0.118, 0.125, 0.137, alpha);
    let _ = cr.fill_preserve();
    if selected {
        cr.set_source_rgb(0.9, 0.91, 0.92);
        cr.set_line_width(2.0);
    } else {
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.18 * alpha);
        cr.set_line_width(1.0);
    }
    let _ = cr.stroke();

    let (text, changed) = match m.overrides.get(k.name) {
        Some(t) => (t.as_str(), true),
        None => (k.label, false),
    };
    if text.is_empty() {
        return;
    }
    let lit = led_of(m, k);
    let (r, g, b) = if changed {
        (1.0, 0.82, 0.4)
    } else if let Some(c) = lit {
        // Beschriftung leuchtet in LED-Farbe, ausgeschaltete LEDs bleiben als dunkles Grau lesbar
        let lum = c.iter().cloned().fold(0.0f32, f32::max);
        if lum < 0.05 {
            (0.32, 0.33, 0.36)
        } else {
            let k = 1.0 / lum.max(0.001);
            let boost = |v: f32| ((v * k).min(1.0) * (0.35 + 0.65 * lum)) as f64;
            (boost(c[0]), boost(c[1]), boost(c[2]))
        }
    } else if enabled {
        (0.9, 0.91, 0.92)
    } else {
        (0.64, 0.66, 0.69)
    };
    // Pango statt Cairos Textfunktion, damit Symbole wie ⇧ oder ⏯ aus Ersatzschriften kommen
    let layout = pangocairo::functions::create_layout(cr);
    let mut size = s * if text.chars().count() > 3 { 0.95 } else { 1.35 };
    let mut font = gtk::pango::FontDescription::from_string("Noto Sans Bold");
    font.set_absolute_size(size * gtk::pango::SCALE as f64);
    layout.set_font_description(Some(&font));
    layout.set_text(text);
    let (_, ext) = layout.pixel_extents();
    let maxw = kw - s * 0.6;
    if ext.width() as f64 > maxw {
        size *= maxw / ext.width() as f64;
        font.set_absolute_size(size * gtk::pango::SCALE as f64);
        layout.set_font_description(Some(&font));
    }
    let (_, ext) = layout.pixel_extents();
    cr.set_source_rgba(r, g, b, alpha);
    cr.move_to(
        x + (kw - ext.width() as f64) / 2.0 - ext.x() as f64,
        y + (kh - ext.height() as f64) / 2.0 - ext.y() as f64,
    );
    pangocairo::functions::show_layout(cr, &layout);
}

impl Default for KeyboardView {
    fn default() -> Self {
        Self::new()
    }
}
