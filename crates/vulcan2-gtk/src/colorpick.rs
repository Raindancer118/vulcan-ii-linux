//! Farbwähler wie Swarms „CHOOSE A COLOR“: Sättigung/Helligkeit-Fläche, Farbtonbalken, HEX und R/G/B,
//! dazu gespeicherte Farben. Liefert jede Änderung sofort über `on_change`.

use gtk::cairo;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use vulcan2_core::lighting::Rgb;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsv {
    /// 0..1
    pub h: f64,
    pub s: f64,
    pub v: f64,
}

impl Hsv {
    pub fn to_rgb(self) -> Rgb {
        let h = (self.h.rem_euclid(1.0)) * 6.0;
        let c = self.v * self.s;
        let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
        let (r, g, b) = match h as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = self.v - c;
        let q = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
        Rgb::new(q(r), q(g), q(b))
    }

    pub fn from_rgb(c: Rgb) -> Hsv {
        let (r, g, b) = (c.r as f64 / 255.0, c.g as f64 / 255.0, c.b as f64 / 255.0);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let d = max - min;
        let h = if d == 0.0 {
            0.0
        } else if max == r {
            ((g - b) / d).rem_euclid(6.0) / 6.0
        } else if max == g {
            ((b - r) / d + 2.0) / 6.0
        } else {
            ((r - g) / d + 4.0) / 6.0
        };
        Hsv {
            h,
            s: if max == 0.0 { 0.0 } else { d / max },
            v: max,
        }
    }
}

/// Gespeicherte Farben (wie Swarms „SAVED COLORS“), in `~/.local/share/vulcan2/colors.txt`
fn saved_path() -> std::path::PathBuf {
    vulcan2_core::profile::data_dir().join("colors.txt")
}

pub fn load_saved() -> Vec<Rgb> {
    let defaults = [
        "#ffffff", "#ff0000", "#ff7a00", "#ffe600", "#00ff4c", "#00e1ff", "#0040ff", "#a400ff",
    ];
    match std::fs::read_to_string(saved_path()) {
        Ok(t) => t.lines().filter_map(Rgb::parse_hex).collect(),
        Err(_) => defaults.iter().filter_map(|h| Rgb::parse_hex(h)).collect(),
    }
}

fn store_saved(c: &[Rgb]) {
    let p = saved_path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, c.iter().map(|c| c.hex()).collect::<Vec<_>>().join("\n"));
}

const MAX_SAVED: usize = 16;

type Listeners = Rc<RefCell<Vec<Box<dyn Fn(Rgb)>>>>;
/// Selbstverweis, damit ein Rechtsklick die Leiste neu aufbauen kann
pub(crate) type Rebuild = Rc<RefCell<Option<Rc<dyn Fn()>>>>;

#[derive(Clone)]
pub struct ColorPicker {
    pub widget: gtk::Box,
    hsv: Rc<Cell<Hsv>>,
    listeners: Listeners,
    sync: Rc<dyn Fn()>,
}

impl ColorPicker {
    pub fn new() -> ColorPicker {
        let hsv = Rc::new(Cell::new(Hsv {
            h: 0.0,
            s: 1.0,
            v: 1.0,
        }));
        let listeners: Listeners = Rc::new(RefCell::new(Vec::new()));
        let widget = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(10)
            .build();

        let sv = gtk::DrawingArea::builder()
            .content_height(130)
            .content_width(200)
            .hexpand(true)
            .build();
        let hue = gtk::DrawingArea::builder()
            .content_height(14)
            .hexpand(true)
            .build();
        {
            let hsv = hsv.clone();
            sv.set_draw_func(move |_, cr, w, h| {
                let (w, h) = (w as f64, h as f64);
                let base = Hsv {
                    h: hsv.get().h,
                    s: 1.0,
                    v: 1.0,
                }
                .to_rgb();
                cr.set_source_rgb(
                    base.r as f64 / 255.0,
                    base.g as f64 / 255.0,
                    base.b as f64 / 255.0,
                );
                rounded(cr, 0.0, 0.0, w, h, 6.0);
                let _ = cr.fill_preserve();
                let white = cairo::LinearGradient::new(0.0, 0.0, w, 0.0);
                white.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 1.0);
                white.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.0);
                let _ = cr.set_source(&white);
                let _ = cr.fill_preserve();
                let black = cairo::LinearGradient::new(0.0, 0.0, 0.0, h);
                black.add_color_stop_rgba(0.0, 0.0, 0.0, 0.0, 0.0);
                black.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 1.0);
                let _ = cr.set_source(&black);
                let _ = cr.fill();
                let c = hsv.get();
                marker(cr, c.s * w, (1.0 - c.v) * h);
            });
        }
        {
            let hsv = hsv.clone();
            hue.set_draw_func(move |_, cr, w, h| {
                let (w, h) = (w as f64, h as f64);
                let g = cairo::LinearGradient::new(0.0, 0.0, w, 0.0);
                for i in 0..=12 {
                    let c = Hsv {
                        h: i as f64 / 12.0,
                        s: 1.0,
                        v: 1.0,
                    }
                    .to_rgb();
                    g.add_color_stop_rgb(
                        i as f64 / 12.0,
                        c.r as f64 / 255.0,
                        c.g as f64 / 255.0,
                        c.b as f64 / 255.0,
                    );
                }
                rounded(cr, 0.0, 0.0, w, h, h / 2.0);
                let _ = cr.set_source(&g);
                let _ = cr.fill();
                marker(cr, hsv.get().h * w, h / 2.0);
            });
        }

        let row = gtk::Box::builder().spacing(8).build();
        let swatch = gtk::DrawingArea::builder()
            .content_width(36)
            .content_height(36)
            .build();
        let hex = gtk::Entry::builder().width_chars(8).max_length(7).build();
        hex.add_css_class("vk");
        let spin = |name: &str| {
            let s = gtk::SpinButton::with_range(0.0, 255.0, 1.0);
            s.set_tooltip_text(Some(name));
            s.set_width_chars(3);
            s
        };
        let (r, g, b) = (spin("Rot"), spin("Grün"), spin("Blau"));
        let lab = |t: &str| {
            let l = gtk::Label::new(Some(t));
            l.add_css_class("hint");
            l
        };
        row.append(&swatch);
        row.append(&lab("HEX"));
        row.append(&hex);
        row.append(&lab("R"));
        row.append(&r);
        row.append(&lab("G"));
        row.append(&g);
        row.append(&lab("B"));
        row.append(&b);

        let saved_row = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .max_children_per_line(16)
            .min_children_per_line(8)
            .column_spacing(6)
            .row_spacing(6)
            .build();
        let save = gtk::Button::with_label("Farbe merken");
        save.add_css_class("btn");
        save.set_halign(gtk::Align::Start);
        let saved_title = gtk::Label::builder()
            .label("GESPEICHERTE FARBEN")
            .xalign(0.0)
            .build();
        saved_title.add_css_class("slot-title");

        widget.append(&sv);
        widget.append(&hue);
        widget.append(&row);
        widget.append(&saved_title);
        widget.append(&saved_row);
        widget.append(&save);

        // Gegenseitige Aktualisierung ohne Schleifen
        let updating = Rc::new(Cell::new(false));
        let sync: Rc<dyn Fn()> = {
            let (hsv, sv, hue, swatch, hex, r, g, b, upd) = (
                hsv.clone(),
                sv.clone(),
                hue.clone(),
                swatch.clone(),
                hex.clone(),
                r.clone(),
                g.clone(),
                b.clone(),
                updating.clone(),
            );
            Rc::new(move || {
                let c = hsv.get().to_rgb();
                upd.set(true);
                if Rgb::parse_hex(&hex.text()) != Some(c) {
                    hex.set_text(&c.hex());
                }
                r.set_value(c.r as f64);
                g.set_value(c.g as f64);
                b.set_value(c.b as f64);
                upd.set(false);
                sv.queue_draw();
                hue.queue_draw();
                swatch.queue_draw();
            })
        };
        {
            let hsv = hsv.clone();
            swatch.set_draw_func(move |_, cr, w, h| {
                let c = hsv.get().to_rgb();
                cr.set_source_rgb(c.r as f64 / 255.0, c.g as f64 / 255.0, c.b as f64 / 255.0);
                cr.arc(
                    w as f64 / 2.0,
                    h as f64 / 2.0,
                    w.min(h) as f64 / 2.0 - 1.0,
                    0.0,
                    2.0 * std::f64::consts::PI,
                );
                let _ = cr.fill();
            });
        }
        let emit: Rc<dyn Fn()> = {
            let (hsv, listeners, sync) = (hsv.clone(), listeners.clone(), sync.clone());
            Rc::new(move || {
                sync();
                let c = hsv.get().to_rgb();
                for f in listeners.borrow().iter() {
                    f(c);
                }
            })
        };
        // Fläche: Ziehen und Klicken setzen Sättigung und Helligkeit
        let pick_sv = {
            let (hsv, emit, sv) = (hsv.clone(), emit.clone(), sv.clone());
            move |x: f64, y: f64| {
                let (w, h) = (sv.width().max(1) as f64, sv.height().max(1) as f64);
                let mut c = hsv.get();
                c.s = (x / w).clamp(0.0, 1.0);
                c.v = 1.0 - (y / h).clamp(0.0, 1.0);
                hsv.set(c);
                emit();
            }
        };
        attach_drag(&sv, pick_sv);
        let pick_h = {
            let (hsv, emit, hue) = (hsv.clone(), emit.clone(), hue.clone());
            move |x: f64, _y: f64| {
                let w = hue.width().max(1) as f64;
                let mut c = hsv.get();
                c.h = (x / w).clamp(0.0, 0.9999);
                hsv.set(c);
                emit();
            }
        };
        attach_drag(&hue, pick_h);
        {
            let (hsv, emit, upd) = (hsv.clone(), emit.clone(), updating.clone());
            hex.connect_changed(move |e| {
                if upd.get() {
                    return;
                }
                if let Some(c) = Rgb::parse_hex(&e.text()) {
                    hsv.set(Hsv::from_rgb(c));
                    emit();
                }
            });
        }
        for s in [&r, &g, &b] {
            let (hsv, emit, upd, r, g, b) = (
                hsv.clone(),
                emit.clone(),
                updating.clone(),
                r.clone(),
                g.clone(),
                b.clone(),
            );
            s.connect_value_changed(move |_| {
                if upd.get() {
                    return;
                }
                hsv.set(Hsv::from_rgb(Rgb::new(
                    r.value() as u8,
                    g.value() as u8,
                    b.value() as u8,
                )));
                emit();
            });
        }
        // Gespeicherte Farben
        let saved = Rc::new(RefCell::new(load_saved()));
        let rebuild: Rebuild = Rc::new(RefCell::new(None));
        let rb: Rc<dyn Fn()> = {
            let (saved, row, hsv, emit, rebuild2) = (
                saved.clone(),
                saved_row.clone(),
                hsv.clone(),
                emit.clone(),
                rebuild.clone(),
            );
            Rc::new(move || {
                while let Some(c) = row.first_child() {
                    row.remove(&c);
                }
                for c in saved.borrow().iter().copied() {
                    let b = gtk::Button::new();
                    b.add_css_class("swatch");
                    b.set_tooltip_text(Some(&format!("{} (Rechtsklick: entfernen)", c.hex())));
                    let css = gtk::CssProvider::new();
                    css.load_from_string(&format!("button {{ background-color: {}; }}", c.hex()));
                    #[allow(deprecated)] // eine Farbe je Knopf, ohne eigene CSS-Klasse pro Farbe
                    b.style_context()
                        .add_provider(&css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
                    {
                        let (hsv, emit) = (hsv.clone(), emit.clone());
                        b.connect_clicked(move |_| {
                            hsv.set(Hsv::from_rgb(c));
                            emit();
                        });
                    }
                    let right = gtk::GestureClick::builder().button(3).build();
                    {
                        let (saved, rebuild) = (saved.clone(), rebuild2.clone());
                        right.connect_released(move |_, _, _, _| {
                            saved.borrow_mut().retain(|x| *x != c);
                            store_saved(&saved.borrow());
                            if let Some(r) = rebuild.borrow().clone() {
                                r();
                            }
                        });
                    }
                    b.add_controller(right);
                    row.insert(&b, -1);
                }
            })
        };
        *rebuild.borrow_mut() = Some(rb.clone());
        rb();
        {
            let (saved, hsv, rb) = (saved.clone(), hsv.clone(), rb.clone());
            save.connect_clicked(move |_| {
                let c = hsv.get().to_rgb();
                let mut s = saved.borrow_mut();
                s.retain(|x| *x != c);
                s.insert(0, c);
                s.truncate(MAX_SAVED);
                store_saved(&s);
                drop(s);
                rb();
            });
        }
        sync();
        ColorPicker {
            widget,
            hsv,
            listeners,
            sync,
        }
    }

    /// Setzt die Farbe von außen, ohne Listener auszulösen
    pub fn set_color(&self, c: Rgb) {
        if self.hsv.get().to_rgb() != c {
            self.hsv.set(Hsv::from_rgb(c));
            (self.sync)();
        }
    }

    pub fn on_change<F: Fn(Rgb) + 'static>(&self, f: F) {
        self.listeners.borrow_mut().push(Box::new(f));
    }
}

fn attach_drag<F: Fn(f64, f64) + Clone + 'static>(area: &gtk::DrawingArea, f: F) {
    let drag = gtk::GestureDrag::new();
    let start = Rc::new(Cell::new((0.0, 0.0)));
    {
        let (f, start) = (f.clone(), start.clone());
        drag.connect_drag_begin(move |_, x, y| {
            start.set((x, y));
            f(x, y);
        });
    }
    drag.connect_drag_update(move |_, dx, dy| {
        let (x, y) = start.get();
        f(x + dx, y + dy);
    });
    area.add_controller(drag);
}

fn rounded(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    use std::f64::consts::PI;
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

fn marker(cr: &cairo::Context, x: f64, y: f64) {
    cr.arc(x, y, 7.0, 0.0, 2.0 * std::f64::consts::PI);
    cr.set_source_rgb(1.0, 1.0, 1.0);
    cr.set_line_width(2.5);
    let _ = cr.stroke_preserve();
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.5);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_hsv_roundtrip_covers_the_spectrum() {
        for r in (0..=255).step_by(17) {
            for g in (0..=255).step_by(51) {
                for b in (0..=255).step_by(85) {
                    let c = Rgb::new(r as u8, g as u8, b as u8);
                    assert_eq!(Hsv::from_rgb(c).to_rgb(), c);
                }
            }
        }
    }

    #[test]
    fn primaries() {
        assert_eq!(
            Hsv {
                h: 0.0,
                s: 1.0,
                v: 1.0
            }
            .to_rgb(),
            Rgb::new(255, 0, 0)
        );
        assert_eq!(
            Hsv {
                h: 1.0 / 3.0,
                s: 1.0,
                v: 1.0
            }
            .to_rgb(),
            Rgb::new(0, 255, 0)
        );
        assert_eq!(
            Hsv {
                h: 0.5,
                s: 0.0,
                v: 1.0
            }
            .to_rgb(),
            Rgb::new(255, 255, 255)
        );
    }
}
