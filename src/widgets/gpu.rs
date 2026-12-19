//! Graphics card: load and temperature.
use super::*;

#[derive(Default)]
pub struct State {}

pub static SPEC: Spec = Spec { id: "gpu", name: "Graphics", height, paint, click: no_click, tick: no_tick, data: no_data, settings: no_settings, animated: still };

fn height(_: &App, size: Size, _w: f32) -> f32 { match size { Size::S => 62.0, _ => 58.0 } }
fn paint(a: &mut App, r: R, _size: Size) {
    a.card(r);
    let g = a.d.gpu.as_ref().map(|g| (g.load, g.deg));
    let teal = a.th.teal;
    match g {
        Some((load, deg)) => { let sub = if deg > 0 { n(&format!("{deg} \u{B0}C")) } else { t("Load").to_string() }; super::mem::gauge(a, r, t("Graphics"), load, &sub, teal) }
        None => super::mem::gauge(a, r, t("Graphics"), 0.0, t("Not found"), teal),
    }
}
