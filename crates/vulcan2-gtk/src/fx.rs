//! Live-Vorschau der Effekte: Farbe je LED zu einem Zeitpunkt.
//!
//! Die Abläufe sind nachempfunden (die Firmware rechnet sie selbst), Tempo, Helligkeit und Farben
//! stammen aus dem eingestellten Profil.

use vulcan2_core::keys::{GRID_H, GRID_W, KEYS};
use vulcan2_core::layout::LED_COUNT;
use vulcan2_core::lighting::{Effect, Lighting, Rgb, BRIGHTNESS_MAX, SPEED_MAX};

pub type Lin = [f32; 3];

/// Unterhalb davon wirkt die Vorschau tot, obwohl die Tastatur noch sichtbar leuchtet
const FLOOR: f32 = 0.12;

/// Leuchtkraft für die Gerätehelligkeit 0..=0x45, wie beim Maono-Ring mit Untergrenze und Gamma
pub fn level(brightness: u8) -> f32 {
    if brightness == 0 {
        return 0.0;
    }
    let x = f32::from(brightness.min(BRIGHTNESS_MAX)) / f32::from(BRIGHTNESS_MAX);
    FLOOR + (1.0 - FLOOR) * x.powf(0.7)
}

/// Tempo 1..=11 als Zyklen je Sekunde (langsam 0,08 bis schnell 1,2)
pub fn rate(speed: u8) -> f64 {
    let s = f64::from(speed.clamp(1, SPEED_MAX) - 1) / f64::from(SPEED_MAX - 1);
    0.08 * (15.0f64).powf(s)
}

pub fn hue(h: f32) -> Lin {
    let h = h.rem_euclid(1.0) * 6.0;
    let x = 1.0 - ((h % 2.0) - 1.0).abs();
    match h as u32 {
        0 => [1.0, x, 0.0],
        1 => [x, 1.0, 0.0],
        2 => [0.0, 1.0, x],
        3 => [0.0, x, 1.0],
        4 => [x, 0.0, 1.0],
        _ => [1.0, 0.0, x],
    }
}

fn rgb(c: Rgb) -> Lin {
    [
        f32::from(c.r) / 255.0,
        f32::from(c.g) / 255.0,
        f32::from(c.b) / 255.0,
    ]
}

fn scale(c: Lin, k: f32) -> Lin {
    [c[0] * k, c[1] * k, c[2] * k]
}

/// Mittelpunkt einer LED im Raster (0..1, 0..1)
fn pos(led: usize) -> Option<(f32, f32)> {
    KEYS.iter().find(|k| k.led == Some(led as u8)).map(|k| {
        (
            (f32::from(k.x) + f32::from(k.w) / 2.0) / f32::from(GRID_W),
            (f32::from(k.y) + f32::from(k.h) / 2.0) / f32::from(GRID_H),
        )
    })
}

/// Grundfarbe des Profils: Palettenfarbe bzw. erste nicht schwarze eigene Farbe, sonst Weiß
fn base_color(l: &Lighting) -> Lin {
    (0..LED_COUNT)
        .map(|i| l.led_color(i))
        .find(|c| *c != Rgb::BLACK)
        .map(rgb)
        .unwrap_or([1.0, 1.0, 1.0])
}

/// Farbe jeder LED zum Zeitpunkt `t` (Sekunden), Helligkeit schon eingerechnet.
pub fn frame(l: &Lighting, t: f64) -> Vec<Lin> {
    let lv = level(l.brightness);
    let r = rate(l.speed);
    let phase = (t * r) as f32;
    let base = base_color(l);
    (0..LED_COUNT)
        .map(|led| {
            let Some((x, y)) = pos(led) else {
                return [0.0; 3];
            };
            // Farbe dieser LED (Palette oder eigene Farbe), Verläufe bleiben so erhalten
            let own = rgb(l.led_color(led));
            let own_or_base = if own.iter().any(|v| *v > 0.0) {
                own
            } else {
                base
            };
            let c = match l.effect {
                Effect::FullyLit => own_or_base,
                Effect::Custom | Effect::Other(_) => own,
                Effect::Colorwave => hue(x * 0.9 - phase),
                Effect::FadeFx => hue(phase * 0.5),
                Effect::Breath => scale(
                    own_or_base,
                    0.5 - 0.5 * (std::f32::consts::TAU * phase).cos(),
                ),
                Effect::Heartbeat => {
                    // zwei kurze Schläge, dann Pause
                    let p = phase.rem_euclid(1.0);
                    let beat = |c: f32| (-((p - c) / 0.05).powi(2)).exp();
                    scale(own_or_base, (beat(0.12) + 0.7 * beat(0.32)).min(1.0))
                }
                Effect::Snake => {
                    // Lichtschweif läuft zeilenweise hin und zurück über die Tastatur
                    let row = (y * 6.0).floor();
                    let along = if row as i32 % 2 == 0 { x } else { 1.0 - x };
                    let s = (row + along) / 6.0;
                    let head = phase.rem_euclid(1.0);
                    let d = (head - s).rem_euclid(1.0);
                    scale(hue(s * 0.6 + phase * 0.1), (1.0 - d * 7.0).max(0.0))
                }
                Effect::Ripple => {
                    // Ringe von wechselnden Startpunkten, Farbe wandert
                    let mut v: Lin = [0.0; 3];
                    for k in 0..3 {
                        let cycle = phase + k as f32 / 3.0;
                        let n = cycle.floor();
                        let cx = (n * 0.618 + k as f32 * 0.37).rem_euclid(1.0);
                        let cy = (n * 0.414 + k as f32 * 0.29).rem_euclid(1.0);
                        let age = cycle - n;
                        let dist = ((x - cx).powi(2) + ((y - cy) * 0.35).powi(2)).sqrt();
                        let ring = (-((dist - age * 0.9) / 0.06).powi(2)).exp() * (1.0 - age);
                        let c = hue(n * 0.21 + k as f32 * 0.33);
                        v = [v[0] + c[0] * ring, v[1] + c[1] * ring, v[2] + c[2] * ring];
                    }
                    [v[0].min(1.0), v[1].min(1.0), v[2].min(1.0)]
                }
                Effect::Aimo => {
                    // ruhige, fließende Farbflächen
                    let h = 0.5
                        + 0.25 * (x * 3.1 + phase * 0.7).sin()
                        + 0.15 * (y * 4.3 - phase * 0.5).sin()
                        + 0.1 * ((x + y) * 5.0 + phase).sin();
                    hue(h + phase * 0.05)
                }
            };
            scale(c, lv)
        })
        .collect()
}

/// Ob sich die Vorschau mit der Zeit ändert (sonst reicht ein Bild)
pub fn animated(e: Effect) -> bool {
    !matches!(e, Effect::FullyLit | Effect::Custom | Effect::Other(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(e: Effect, brightness: u8) -> Lighting {
        Lighting::new(0, e, 6, brightness, vec![Rgb::new(255, 0, 0); LED_COUNT])
    }

    #[test]
    fn brightness_maps_to_floor_and_full() {
        assert_eq!(level(0), 0.0);
        assert!((level(1) - FLOOR).abs() < 0.05);
        assert!((level(BRIGHTNESS_MAX) - 1.0).abs() < 1e-6);
        assert!(level(20) < level(40));
    }

    #[test]
    fn off_means_dark_everywhere() {
        for e in Effect::ALL {
            assert!(
                frame(&light(e, 0), 3.0)
                    .iter()
                    .all(|c| c.iter().all(|v| *v == 0.0)),
                "{e:?}"
            );
        }
    }

    #[test]
    fn fully_lit_shows_the_profile_color_scaled() {
        let f = frame(&light(Effect::FullyLit, BRIGHTNESS_MAX), 0.0);
        assert_eq!(f[0x02], [1.0, 0.0, 0.0]);
        let dim = frame(&light(Effect::FullyLit, 0x10), 0.0);
        assert!(dim[0x02][0] < 1.0 && dim[0x02][0] > 0.0);
    }

    #[test]
    fn colorwave_moves_and_faster_is_faster() {
        let l = light(Effect::Colorwave, BRIGHTNESS_MAX);
        assert_ne!(frame(&l, 0.0)[0x02], frame(&l, 0.5)[0x02]);
        assert!(rate(SPEED_MAX) > rate(1) * 10.0);
        assert!(animated(Effect::Colorwave) && !animated(Effect::Custom));
    }

    #[test]
    fn colorwave_runs_right_to_left_like_the_keyboard() {
        let l = light(Effect::Colorwave, BRIGHTNESS_MAX);
        let leds: Vec<(usize, f32)> = (0..LED_COUNT)
            .filter_map(|i| pos(i).map(|(x, _)| (i, x)))
            .collect();
        let (l1, x1) = *leds.iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let (l2, x2) = *leds.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        // Was jetzt rechts leuchtet, steht nach dt links
        let dt = f64::from((x2 - x1) * 0.9) / rate(l.speed);
        let (now, later) = (frame(&l, 10.0), frame(&l, 10.0 + dt));
        for k in 0..3 {
            assert!((later[l1][k] - now[l2][k]).abs() < 1e-3, "{:?} {:?}", later[l1], now[l2]);
        }
    }

    #[test]
    fn every_effect_lights_something_at_full_brightness() {
        for e in Effect::ALL.into_iter().filter(|e| *e != Effect::Custom) {
            let l = light(e, BRIGHTNESS_MAX);
            let lit = (0..40).any(|i| {
                frame(&l, f64::from(i) * 0.37)
                    .iter()
                    .any(|c| c.iter().any(|v| *v > 0.3))
            });
            assert!(lit, "{e:?} bleibt dunkel");
        }
    }

    #[test]
    fn hue_wheel_primaries() {
        assert_eq!(hue(0.0), [1.0, 0.0, 0.0]);
        assert_eq!(hue(1.0 / 3.0), [0.0, 1.0, 0.0]);
        assert_eq!(hue(2.0 / 3.0), [0.0, 0.0, 1.0]);
    }
}
