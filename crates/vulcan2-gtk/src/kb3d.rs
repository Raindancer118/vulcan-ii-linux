//! 3D-Ansicht der Vulcan II: schwebende Kappen über einer Alu-Platte, perspektivisch gekippt, per Ziehen drehbar.
//!
//! Eigenes Modell aus dem Tastenkatalog (Raster in Viertel-Einheiten), gezeichnet mit Cairo:
//! Projektion, Maleralgorithmus (hinten zuerst), Beschriftung per affiner Abbildung auf die Kappenoberseite.

use crate::kbview::Model;
use gtk::cairo;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;
use vulcan2_core::keys::{Key, GRID_H, GRID_W, KEYS};

type P3 = [f64; 3];
type P2 = (f64, f64);
/// Oberseiten der Kappen für Klicks, von hinten nach vorn
type Hits = Rc<RefCell<Vec<(&'static str, [P2; 4])>>>;

/// Höhen in Raster-Einheiten (eine Taste ist 4 breit)
const PLATE_TOP: f64 = 0.0;
const PLATE_THICK: f64 = 2.2;
const CAP_BOTTOM: f64 = 1.1;
const CAP_TOP: f64 = 3.0;
const CAP_INSET: f64 = 0.55;
const GAP: f64 = 0.3;
/// Plattenrand um die Tasten und Handballenauflage
const MARGIN: f64 = 1.6;
const REST_GAP: f64 = 0.25;
const REST_DEPTH: f64 = 9.0;

#[derive(Clone, Copy)]
pub struct Camera {
    /// Neigung zum Betrachter (0 = Draufsicht)
    pub pitch: f64,
    /// Drehung um die Hochachse
    pub yaw: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Camera {
            pitch: 38f64.to_radians(),
            yaw: -5f64.to_radians(),
        }
    }
}

struct View {
    cam: Camera,
    scale: f64,
    ox: f64,
    oy: f64,
}

impl View {
    fn raw(&self, p: P3) -> (f64, f64, f64) {
        let (cx, cy) = (
            f64::from(GRID_W) / 2.0,
            (f64::from(GRID_H) + REST_GAP + REST_DEPTH) / 2.0,
        );
        let (x, y, z) = (p[0] - cx, p[1] - cy, p[2]);
        let (sy, cyw) = self.cam.yaw.sin_cos();
        let x1 = x * cyw - y * sy;
        let y1 = x * sy + y * cyw;
        let (sp, cp) = self.cam.pitch.sin_cos();
        let screen_y = y1 * cp - z * sp;
        let depth = y1 * sp + z * cp;
        // Perspektive: Abstand der Kamera in Raster-Einheiten
        let d = 160.0;
        let k = d / (d - depth);
        (x1 * k, screen_y * k, depth)
    }

    fn p(&self, p: P3) -> P2 {
        let (x, y, _) = self.raw(p);
        (self.ox + x * self.scale, self.oy + y * self.scale)
    }

    fn depth(&self, p: P3) -> f64 {
        self.raw(p).2
    }
}

pub struct Keyboard3d {
    pub area: gtk::DrawingArea,
    pub model: Rc<RefCell<Model>>,
    cam: Rc<Cell<Camera>>,
    hits: Hits,
}

impl Clone for Keyboard3d {
    fn clone(&self) -> Self {
        Keyboard3d {
            area: self.area.clone(),
            model: self.model.clone(),
            cam: self.cam.clone(),
            hits: self.hits.clone(),
        }
    }
}

fn poly(cr: &cairo::Context, pts: &[P2]) {
    cr.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        cr.line_to(p.0, p.1);
    }
    cr.close_path();
}

fn inside(pt: P2, q: &[P2; 4]) -> bool {
    let mut sign = 0.0;
    for i in 0..4 {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        let c = (b.0 - a.0) * (pt.1 - a.1) - (b.1 - a.1) * (pt.0 - a.0);
        if c != 0.0 {
            if sign != 0.0 && c.signum() != sign {
                return false;
            }
            sign = c.signum();
        }
    }
    true
}

impl Keyboard3d {
    pub fn new(model: Rc<RefCell<Model>>) -> Keyboard3d {
        let area = gtk::DrawingArea::builder()
            .hexpand(true)
            .vexpand(true)
            .content_height(320)
            .content_width(600)
            .build();
        let cam = Rc::new(Cell::new(Camera::default()));
        let hits = Rc::new(RefCell::new(Vec::new()));
        let (m, c, h) = (model.clone(), cam.clone(), hits.clone());
        area.set_draw_func(move |_, cr, w, hgt| {
            draw(
                cr,
                w as f64,
                hgt as f64,
                &m.borrow(),
                c.get(),
                &mut h.borrow_mut(),
            )
        });
        let kb = Keyboard3d {
            area,
            model,
            cam,
            hits,
        };
        kb.connect_orbit();
        kb
    }

    pub fn redraw(&self) {
        self.area.queue_draw();
    }

    /// Ziehen dreht und kippt, Doppelklick stellt die Ausgangslage wieder her
    fn connect_orbit(&self) {
        let drag = gtk::GestureDrag::new();
        let start = Rc::new(Cell::new(Camera::default()));
        {
            let (cam, start) = (self.cam.clone(), start.clone());
            drag.connect_drag_begin(move |_, _, _| start.set(cam.get()));
        }
        {
            let (cam, start, area) = (self.cam.clone(), start.clone(), self.area.clone());
            drag.connect_drag_update(move |_, dx, dy| {
                let s = start.get();
                cam.set(Camera {
                    yaw: (s.yaw + dx * 0.006).clamp(-0.9, 0.9),
                    pitch: (s.pitch + dy * 0.006).clamp(0.0, 1.25),
                });
                area.queue_draw();
            });
        }
        self.area.add_controller(drag);
        let dbl = gtk::GestureClick::new();
        {
            let (cam, area) = (self.cam.clone(), self.area.clone());
            dbl.connect_pressed(move |_, n, _, _| {
                if n == 2 {
                    cam.set(Camera::default());
                    area.queue_draw();
                }
            });
        }
        self.area.add_controller(dbl);
    }

    /// Klick (ohne Ziehen) auf eine Kappe
    pub fn connect_key<F: Fn(&'static str) + 'static>(&self, f: F) {
        let click = gtk::GestureClick::new();
        let hits = self.hits.clone();
        let pressed = Rc::new(Cell::new((0.0, 0.0)));
        {
            let p = pressed.clone();
            click.connect_pressed(move |_, _, x, y| p.set((x, y)));
        }
        click.connect_released(move |_, n, x, y| {
            let (px, py) = pressed.get();
            if n != 1 || (x - px).hypot(y - py) > 4.0 {
                return;
            }
            // vorderste Kappe gewinnt: Trefferliste ist von hinten nach vorn sortiert
            if let Some((name, _)) = hits.borrow().iter().rev().find(|(_, q)| inside((x, y), q)) {
                f(name);
            }
        });
        self.area.add_controller(click);
    }
}

fn lum(c: [f32; 3]) -> f64 {
    c.iter().cloned().fold(0.0f32, f32::max) as f64
}

fn draw(
    cr: &cairo::Context,
    w: f64,
    h: f64,
    m: &Model,
    cam: Camera,
    hits: &mut Vec<(&'static str, [P2; 4])>,
) {
    let gw = f64::from(GRID_W);
    let gh = f64::from(GRID_H);
    let (x0, y0, x1, y1) = (-MARGIN, -MARGIN, gw + MARGIN, gh + MARGIN);
    let rest = (
        x0 + 6.0,
        y1 + REST_GAP,
        x1 - 6.0,
        y1 + REST_GAP + REST_DEPTH,
    );

    // Maßstab so wählen, dass Platte und Auflage hineinpassen
    let probe = View {
        cam,
        scale: 1.0,
        ox: 0.0,
        oy: 0.0,
    };
    let corners = [
        [x0, y0, PLATE_TOP],
        [x1, y0, PLATE_TOP],
        [x0, rest.3, -PLATE_THICK],
        [x1, rest.3, -PLATE_THICK],
        [x0, y0, CAP_TOP],
        [x1, y1, CAP_TOP],
    ];
    let pts: Vec<P2> = corners.iter().map(|c| probe.p(*c)).collect();
    let (minx, maxx) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    let (miny, maxy) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    let scale = ((w - 16.0) / (maxx - minx)).min((h - 16.0) / (maxy - miny));
    let v = View {
        cam,
        scale,
        ox: w / 2.0 - (minx + maxx) / 2.0 * scale,
        oy: h / 2.0 - (miny + maxy) / 2.0 * scale,
    };

    // Handballenauflage
    slab(
        cr,
        &v,
        rest,
        PLATE_TOP - 0.35,
        -PLATE_THICK,
        (0.075, 0.08, 0.09),
        (0.045, 0.048, 0.055),
    );
    // Platte: Oberseite gebürstetes Alu, Vorderkante dunkler
    slab(
        cr,
        &v,
        (x0, y0, x1, y1),
        PLATE_TOP,
        -PLATE_THICK,
        (0.16, 0.165, 0.18),
        (0.08, 0.085, 0.095),
    );
    brushed(cr, &v, (x0, y0, x1, y1));

    // Unterglühen der Schalter auf der Platte
    if let Some(colors) = &m.colors {
        for k in KEYS {
            if let Some(c) = k.led.and_then(|l| colors.get(l as usize)) {
                underglow(cr, &v, k, *c);
            }
        }
    }

    knob(cr, &v);

    // Kappen von hinten nach vorn
    let mut order: Vec<&Key> = KEYS.iter().collect();
    order.sort_by(|a, b| {
        let da = v.depth([
            a.x as f64 + a.w as f64 / 2.0,
            a.y as f64 + a.h as f64 / 2.0,
            CAP_TOP,
        ]);
        let db = v.depth([
            b.x as f64 + b.w as f64 / 2.0,
            b.y as f64 + b.h as f64 / 2.0,
            CAP_TOP,
        ]);
        da.partial_cmp(&db).unwrap()
    });
    hits.clear();
    for k in order {
        let q = cap(cr, &v, k, m);
        hits.push((k.name, q));
    }
}

/// Quader mit sichtbarer Ober- und Vorderseite (und Seiten bei Drehung)
fn slab(
    cr: &cairo::Context,
    v: &View,
    r: (f64, f64, f64, f64),
    top: f64,
    bottom: f64,
    top_rgb: (f64, f64, f64),
    side_rgb: (f64, f64, f64),
) {
    let (x0, y0, x1, y1) = r;
    let t = [
        v.p([x0, y0, top]),
        v.p([x1, y0, top]),
        v.p([x1, y1, top]),
        v.p([x0, y1, top]),
    ];
    let b = [
        v.p([x0, y0, bottom]),
        v.p([x1, y0, bottom]),
        v.p([x1, y1, bottom]),
        v.p([x0, y1, bottom]),
    ];
    cr.set_source_rgb(side_rgb.0, side_rgb.1, side_rgb.2);
    for (i, j) in [(3usize, 2usize), (0, 3), (1, 2)] {
        poly(cr, &[t[i], t[j], b[j], b[i]]);
        let _ = cr.fill();
    }
    cr.set_source_rgb(top_rgb.0, top_rgb.1, top_rgb.2);
    poly(cr, &t);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.10);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
}

/// Feine Schliffspuren auf der Alu-Platte
fn brushed(cr: &cairo::Context, v: &View, r: (f64, f64, f64, f64)) {
    let (x0, y0, x1, y1) = r;
    cr.set_line_width(0.6);
    let mut y = y0 + 0.4;
    let mut i = 0;
    while y < y1 {
        let a = if i % 3 == 0 { 0.035 } else { 0.018 };
        cr.set_source_rgba(1.0, 1.0, 1.0, a);
        let (p, q) = (v.p([x0 + 0.3, y, PLATE_TOP]), v.p([x1 - 0.3, y, PLATE_TOP]));
        cr.move_to(p.0, p.1);
        cr.line_to(q.0, q.1);
        let _ = cr.stroke();
        y += 0.45;
        i += 1;
    }
}

fn underglow(cr: &cairo::Context, v: &View, k: &Key, c: [f32; 3]) {
    let l = lum(c);
    if l < 0.02 {
        return;
    }
    // Schein unter der Kappe: Ellipse in Kappenform, etwas größer als die Kappe
    let (cx, cy) = (k.x as f64 + k.w as f64 / 2.0, k.y as f64 + k.h as f64 / 2.0);
    let (rx, ry) = (k.w as f64 / 2.0 + 1.1, k.h as f64 / 2.0 + 1.1);
    let centre = v.p([cx, cy, PLATE_TOP]);
    let ex = v.p([cx + rx, cy, PLATE_TOP]);
    let ey = v.p([cx, cy + ry, PLATE_TOP]);
    let (sx, sy) = (
        (ex.0 - centre.0).hypot(ex.1 - centre.1),
        (ey.0 - centre.0).hypot(ey.1 - centre.1),
    );
    if sx < 0.5 || sy < 0.5 {
        return;
    }
    let g = cairo::RadialGradient::new(0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
    let (r, gg, b) = (c[0] as f64, c[1] as f64, c[2] as f64);
    g.add_color_stop_rgba(0.0, r, gg, b, 0.9 * l);
    g.add_color_stop_rgba(0.6, r, gg, b, 0.35 * l);
    g.add_color_stop_rgba(1.0, r, gg, b, 0.0);
    cr.save().ok();
    cr.translate(centre.0, centre.1);
    cr.scale(sx, sy);
    let _ = cr.set_source(&g);
    cr.arc(0.0, 0.0, 1.0, 0.0, 2.0 * PI);
    let _ = cr.fill();
    cr.restore().ok();
}

/// Lautstärkeknopf rechts neben den Medientasten: Zylinder mit Rändelung
fn knob(cr: &cairo::Context, v: &View) {
    let (cx, cy, r) = (88.0, 2.0, 1.9);
    let (low, high) = (PLATE_TOP, CAP_TOP + 0.6);
    let n = 40;
    let ring = |z: f64| -> Vec<P2> {
        (0..n)
            .map(|i| {
                let a = i as f64 / n as f64 * 2.0 * PI;
                v.p([cx + r * a.cos(), cy + r * a.sin(), z])
            })
            .collect()
    };
    let (bot, top) = (ring(low), ring(high));
    // Mantel als Streifen, vordere Hälfte heller
    for i in 0..n {
        let j = (i + 1) % n;
        let a = (i as f64 + 0.5) / n as f64 * 2.0 * PI;
        let shade = 0.09 + 0.07 * a.sin().max(0.0) + if i % 2 == 0 { 0.012 } else { 0.0 };
        poly(cr, &[top[i], top[j], bot[j], bot[i]]);
        cr.set_source_rgb(shade, shade * 1.02, shade * 1.1);
        let _ = cr.fill();
    }
    poly(cr, &top);
    cr.set_source_rgb(0.15, 0.155, 0.17);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.14);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
}

fn round_key(k: &Key) -> bool {
    matches!(k.name, "prev" | "playpause" | "next")
}

/// Kappe: Seiten schräg nach innen, Oberseite mit Beschriftung. Liefert das Oberseiten-Viereck für Klicks.
fn cap(cr: &cairo::Context, v: &View, k: &Key, m: &Model) -> [P2; 4] {
    let (bx0, by0) = (k.x as f64 + GAP, k.y as f64 + GAP);
    let (bx1, by1) = ((k.x + k.w) as f64 - GAP, (k.y + k.h) as f64 - GAP);
    let (tx0, ty0, tx1, ty1) = (
        bx0 + CAP_INSET,
        by0 + CAP_INSET * 0.6,
        bx1 - CAP_INSET,
        by1 - CAP_INSET * 1.2,
    );
    let (bottom, top) = if round_key(k) {
        (CAP_BOTTOM + 0.4, CAP_TOP - 0.6)
    } else {
        (CAP_BOTTOM, CAP_TOP)
    };
    let b = [
        v.p([bx0, by0, bottom]),
        v.p([bx1, by0, bottom]),
        v.p([bx1, by1, bottom]),
        v.p([bx0, by1, bottom]),
    ];
    let t = [
        v.p([tx0, ty0, top]),
        v.p([tx1, ty0, top]),
        v.p([tx1, ty1, top]),
        v.p([tx0, ty1, top]),
    ];
    let enabled = m.enabled.as_ref().is_none_or(|e| e.contains(&k.name));
    let selected = m.selected == Some(k.name);
    let dim = if enabled { 1.0 } else { 0.45 };
    let lit = m
        .colors
        .as_ref()
        .and_then(|c| k.led.and_then(|l| c.get(l as usize)).copied());

    // Seiten: vorne am hellsten (Licht von vorn oben), links/rechts dunkler; Lichtsaum unten aus der LED
    let faces = [
        (3usize, 2usize, 0.20),
        (0, 3, 0.13),
        (1, 2, 0.13),
        (0, 1, 0.10),
    ];
    for (i, j, shade) in faces {
        poly(cr, &[t[i], t[j], b[j], b[i]]);
        cr.set_source_rgba(shade * 0.55, shade * 0.57, shade * 0.62, 1.0);
        let _ = cr.fill_preserve();
        if let Some(c) = lit {
            let l = lum(c);
            if l > 0.02 {
                let (p, q) = (b[i], b[j]);
                let top_mid = ((t[i].0 + t[j].0) / 2.0, (t[i].1 + t[j].1) / 2.0);
                let g = cairo::LinearGradient::new(
                    (p.0 + q.0) / 2.0,
                    (p.1 + q.1) / 2.0,
                    top_mid.0,
                    top_mid.1,
                );
                g.add_color_stop_rgba(0.0, c[0] as f64, c[1] as f64, c[2] as f64, 0.55 * l);
                g.add_color_stop_rgba(0.6, c[0] as f64, c[1] as f64, c[2] as f64, 0.0);
                let _ = cr.set_source(&g);
                let _ = cr.fill_preserve();
            }
        }
        cr.new_path();
    }
    // Oberseite
    poly(cr, &t);
    cr.set_source_rgba(0.125 * dim, 0.13 * dim, 0.145 * dim, 1.0);
    let _ = cr.fill_preserve();
    if selected {
        cr.set_source_rgb(0.9, 0.91, 0.92);
        cr.set_line_width(2.0);
    } else {
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.09);
        cr.set_line_width(1.0);
    }
    let _ = cr.stroke();

    legend(cr, k, &t, m, lit, enabled);
    t
}

fn legend(
    cr: &cairo::Context,
    k: &Key,
    t: &[P2; 4],
    m: &Model,
    lit: Option<[f32; 3]>,
    enabled: bool,
) {
    let (text, changed) = match m.overrides.get(k.name) {
        Some(s) => (s.as_str(), true),
        None => (k.label, false),
    };
    if text.is_empty() {
        return;
    }
    // Einheitsquadrat der Oberseite -> Bildschirm (affin über drei Ecken)
    let (o, u, w) = (t[0], t[1], t[3]);
    let (ux, uy, vx, vy) = (u.0 - o.0, u.1 - o.1, w.0 - o.0, w.1 - o.1);
    if ux.abs() < 1.0 || vy.abs() < 1.0 {
        return;
    }
    let (r, g, b) = if changed {
        (1.0, 0.82, 0.4)
    } else if let Some(c) = lit {
        let l = lum(c);
        if l < 0.05 {
            (0.30, 0.31, 0.34)
        } else {
            let k = 1.0 / (l as f32).max(0.001);
            let f = |x: f32| ((x * k).min(1.0) as f64) * (0.35 + 0.65 * l);
            (f(c[0]), f(c[1]), f(c[2]))
        }
    } else if enabled {
        (0.88, 0.89, 0.9)
    } else {
        (0.45, 0.46, 0.5)
    };
    cr.save().ok();
    // Kappen-Koordinaten: Breite 100, Höhe 100 * Seitenverhältnis
    let aspect = (k.h as f64 / k.w as f64).max(0.2);
    cr.transform(cairo::Matrix::new(
        ux / 100.0,
        uy / 100.0,
        vx / (100.0 * aspect),
        vy / (100.0 * aspect),
        o.0,
        o.1,
    ));
    let layout = pangocairo::functions::create_layout(cr);
    let mut size = if text.chars().count() > 3 { 22.0 } else { 34.0 } / (k.w as f64 / 4.0);
    let mut font = gtk::pango::FontDescription::from_string("Noto Sans Bold");
    font.set_absolute_size(size * gtk::pango::SCALE as f64);
    layout.set_font_description(Some(&font));
    layout.set_text(text);
    let (_, ext) = layout.pixel_extents();
    if ext.width() as f64 > 84.0 {
        size *= 84.0 / ext.width() as f64;
        font.set_absolute_size(size * gtk::pango::SCALE as f64);
        layout.set_font_description(Some(&font));
    }
    let (_, ext) = layout.pixel_extents();
    let hgt = 100.0 * aspect;
    cr.move_to(
        (100.0 - ext.width() as f64) / 2.0 - ext.x() as f64,
        (hgt - ext.height() as f64) / 2.0 - ext.y() as f64,
    );
    cr.set_source_rgb(r, g, b);
    pangocairo::functions::show_layout(cr, &layout);
    cr.restore().ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_test_inside_quad() {
        let q = [(0.0, 0.0), (10.0, 0.0), (12.0, 8.0), (-2.0, 8.0)];
        assert!(inside((5.0, 4.0), &q));
        assert!(!inside((20.0, 4.0), &q));
    }

    #[test]
    fn front_rows_are_closer_than_back_rows() {
        let v = View {
            cam: Camera::default(),
            scale: 1.0,
            ox: 0.0,
            oy: 0.0,
        };
        assert!(v.depth([40.0, 22.0, CAP_TOP]) > v.depth([40.0, 0.0, CAP_TOP]));
        // höhere Punkte erscheinen weiter oben
        assert!(v.p([40.0, 10.0, CAP_TOP]).1 < v.p([40.0, 10.0, 0.0]).1);
    }
}
