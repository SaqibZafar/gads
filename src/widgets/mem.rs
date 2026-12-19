//! Memory in use.
use super::*;

#[derive(Default)]
pub struct State {}

pub static SPEC: Spec = Spec { id: "mem", name: "Memory", height, paint, click: no_click, tick: no_tick, data: no_data, settings: no_settings, animated: still };

fn height(_: &App, size: Size, _w: f32) -> f32 { match size { Size::S => 62.0, _ => 58.0 } }
fn paint(a: &mut App, r: R, _size: Size) {
    a.card(r);
    let (pct, used, total) = (a.d.mem_pct, a.d.mem_used, a.d.mem_total);
    let sub = n(&tf("{0} of {1} GB", &[&format!("{:.1}", used as f64 / 1073741824.0), &format!("{:.0}", total as f64 / 1073741824.0)]));
    gauge(a, r, t("Memory"), pct, &sub, a.th.violet);
}
/// A ring with its number inside, a name and one line under it. Memory and graphics share it.
pub fn gauge(a: &mut App, r: R, name: &str, pct: f32, sub: &str, c: Argb) {
    let (ink, ink2, track, amber) = (a.th.ink, a.th.ink2, a.th.track, a.th.amber);
    let x = r.x + 12.0;
    a.g.ring(x + 18.0, r.y + r.h / 2.0, 15.5, 4.5, pct, track, if pct > 88.0 { amber } else { c });
    a.g.text(&n(&format!("{pct:.0}")), x, r.y + r.h / 2.0 - 9.5, 36.0, 18.0, META, 600, ink, Al::C);
    a.g.text(name, x + 44.0, r.y + r.h / 2.0 - 17.0, r.w - 68.0, 17.0, BODY, 600, ink, Al::L);
    a.g.text(sub, x + 44.0, r.y + r.h / 2.0, r.w - 68.0, 17.0, META, 400, ink2, Al::L);
}
