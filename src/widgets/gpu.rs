//! Graphics card: load and temperature.
use super::*;

#[derive(Default)]
pub struct State {}

pub static SPEC: Spec = Spec { id: "gpu", name: "Graphics", height, paint, click: no_click, tick: no_tick, data: no_data, settings: no_settings, animated: still };

/// Large has nothing more to say than medium, so it is the same card.
fn height(_: &App, size: Size, _w: f32) -> f32 { match size { Size::S => 62.0, _ => 58.0 } }
fn paint(a: &mut App, r: R, size: Size) {
    a.card(r);
    let g = a.d.gpu.as_ref().map(|g| (g.load, g.deg));
    let teal = a.th.teal;
    let (load, sub) = match g {
        Some((load, deg)) => (load, if deg > 0 { n(&format!("{deg} \u{B0}C")) } else { t("Load").to_string() }),
        None => (0.0, t("Not found").to_string()),
    };
    if size == Size::S { super::mem::small(a, r, t("Graphics"), load, &sub, teal) } else { super::mem::gauge(a, r, t("Graphics"), load, &sub, teal) }
}
