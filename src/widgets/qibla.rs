//! Qibla and sun. Not built yet: this placeholder draws an empty card so the dock runs while the widget is written.
use super::*;

#[derive(Default)]
pub struct State {}

pub static SPEC: Spec = Spec { id: "qibla", name: "Qibla and sun", height, paint, click: no_click, tick: no_tick, data: no_data, settings: no_settings, animated: still };

fn height(_: &App, size: Size, _w: f32) -> f32 { match size { Size::S => 62.0, Size::M => 72.0, Size::L => 190.0 } }
fn paint(a: &mut App, r: R, _size: Size) {
    a.card(r);
    let ink = a.th.ink;
    a.g.text(t("Qibla and sun"), r.x + 12.0, r.y + 8.0, r.w - 24.0, 18.0, BODY, 600, ink, Al::L);
}
