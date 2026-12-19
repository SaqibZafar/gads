//! Memory in use.
use super::*;

#[derive(Default)]
pub struct State {}

pub static SPEC: Spec = Spec { id: "mem", name: "Memory", height, paint, click: no_click, tick: no_tick, data: no_data, settings: no_settings, animated: still };

/// Use above this is shown in amber.
const FULL: f32 = 88.0;
/// Large has nothing more to say than medium, so it is the same card.
fn height(_: &App, size: Size, _w: f32) -> f32 { match size { Size::S => 62.0, _ => 58.0 } }
fn paint(a: &mut App, r: R, size: Size) {
    a.card(r);
    let (pct, used, total) = (a.d.mem_pct, a.d.mem_used, a.d.mem_total);
    let sub = n(&tf("{0} of {1} GB", &[&gb(used, 1), &gb(total, 0)]));
    if size == Size::S { small(a, r, t("Memory"), pct, &sub, a.th.violet) } else { gauge(a, r, t("Memory"), pct, &sub, a.th.violet) }
}
/// Bytes as gigabytes with the given decimals, such as "30.9".
pub fn gb(b: u64, decimals: usize) -> String { format!("{:.*}", decimals, b as f64 / 1073741824.0) }
/// A ring with its number inside, a name and one line under it. Memory and graphics share it.
pub fn gauge(a: &mut App, r: R, name: &str, pct: f32, sub: &str, c: Argb) {
    let (ink, ink2, track, amber) = (a.th.ink, a.th.ink2, a.th.track, a.th.amber);
    let x = r.x + 12.0;
    a.g.ring(x + 18.0, r.y + r.h / 2.0, 15.5, 4.5, pct.clamp(0.0, 100.0), track, if pct > FULL { amber } else { c });
    a.g.text(&n(&format!("{pct:.0}")), x, r.y + r.h / 2.0 - 9.5, 36.0, 18.0, META, 600, ink, Al::C);
    a.g.text(name, x + 44.0, r.y + r.h / 2.0 - 17.0, r.w - 68.0, 17.0, BODY, 600, ink, Al::L);
    a.g.text(sub, x + 44.0, r.y + r.h / 2.0, r.w - 68.0, 17.0, META, 400, ink2, Al::L);
}
/// The small tile: the ring, then the name as a label and the figure under it.
pub fn small(a: &mut App, r: R, name: &str, pct: f32, sub: &str, c: Argb) {
    let (ink, ink2, track, amber) = (a.th.ink, a.th.ink2, a.th.track, a.th.amber);
    let (x, cy) = (r.x + 10.0, r.y + r.h / 2.0);
    a.g.ring(x + 18.0, cy, 16.0, 4.0, pct.clamp(0.0, 100.0), track, if pct > FULL { amber } else { c });
    a.g.text(&n(&format!("{pct:.0}")), x, cy - 9.0, 36.0, 18.0, 12.0, 600, ink, Al::C);
    let (tx, tw) = (x + 45.0, r.w - 65.0);
    a.g.text(name, tx, cy - 17.0, tw, 16.0, META, 400, ink2, Al::L);
    a.g.text(sub, tx, cy, tw, 17.0, META, 400, ink, Al::L);
}

#[cfg(test)]
mod tests {
    #[test]
    fn gigabytes() {
        assert_eq!(super::gb(33178730496, 1), "30.9");
        assert_eq!(super::gb(34359738368, 0), "32");
        assert_eq!(super::gb(0, 1), "0.0");
    }
}
