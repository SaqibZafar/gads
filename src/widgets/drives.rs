//! Drives: free space and read and write speed for each.
use super::*;

#[derive(Default)]
pub struct State {}
use crate::ui::{bytes, rate};

pub static SPEC: Spec = Spec { id: "drives", name: "Drives", height, paint, click: no_click, tick: no_tick, data: no_data, settings: no_settings, animated: still };

fn height(a: &App, size: Size, _w: f32) -> f32 { match size { Size::S => 62.0, _ => 32.0 + a.d.drives.len() as f32 * 37.0 } }
fn paint(a: &mut App, r: R, size: Size) {
    a.card(r);
    let (ink, ink2, dim, accent, teal, amber, track) = (a.th.ink, a.th.ink2, a.th.dim, a.th.accent, a.th.teal, a.th.amber, a.th.track);
    let grey = mix(ink2, track | 0xFF000000, 0.35);
    if size == Size::S {
        // The fullest drive, since that is the one that needs attention first.
        let Some(d) = a.d.drives.iter().min_by(|x, y| (x.free as f64 / x.total.max(1) as f64).total_cmp(&(y.free as f64 / y.total.max(1) as f64))) else { return };
        let (l, f, total) = (d.letter, d.free, d.total);
        let free = f as f32 / total.max(1) as f32;
        let low = free < 0.15;
        let (x, w) = (r.x + 10.0, r.w - 20.0);
        a.g.text(&format!("{l}:"), x, r.y + 8.0, 22.0, 18.0, BODY, 600, ink, Al::L);
        a.g.text(&n(&tf("{0} free", &[&bytes(f)])), x + 22.0, r.y + 8.0, w - 22.0, 18.0, META, 400, if low { amber } else { ink2 }, Al::L);
        a.g.fill(x, r.y + 31.0, w, 5.0, 2.5, track);
        a.g.fill(x, r.y + 31.0, w * (1.0 - free), 5.0, 2.5, if low { amber } else { grey });
        a.g.text(&n(&tf("of {0}", &[&bytes(total)])), x, r.y + 40.0, w, 16.0, META, 400, ink2, Al::L);
        return;
    }
    let (ix, iw, y) = (r.x + 12.0, r.w - 24.0, r.y);
    a.g.text(t("Drives"), ix, y + 8.0, 80.0, 16.0, BODY, 600, ink, Al::L);
    for (l, c, rx) in [(t("Read"), accent, iw - 48.0), (t("Write"), teal, iw)] {
        let w = a.g.width(l, META, 400);
        a.g.text(l, ix + rx - w - 2.0, y + 8.0, w + 2.0, 16.0, META, 400, ink2, Al::R);
        a.g.dot(ix + rx - w - 7.0, y + 16.5, 3.0, c);
    }
    for i in 0..a.d.drives.len() {
        let d = &a.d.drives[i];
        let ry = y + 28.0 + i as f32 * 37.0;
        let free = d.free as f32 / d.total.max(1) as f32;
        let low = free < 0.15;
        let (l, f, rd, wr) = (d.letter, d.free, d.r, d.w);
        let max = d.rh.iter().chain(&d.wh).cloned().fold(1048576.0, f32::max);
        a.g.text(&format!("{l}:"), ix, ry, 20.0, 18.0, BODY, 600, ink, Al::L);
        a.g.text(&n(&tf("{0} free", &[&bytes(f)])), ix + 20.0, ry, 88.0, 18.0, META, 400, if low { amber } else { ink2 }, Al::L);
        a.g.fill(ix, ry + 21.0, 100.0, 5.0, 2.5, track);
        a.g.fill(ix, ry + 21.0, 100.0 * (1.0 - free), 5.0, 2.5, if low { amber } else { grey });
        let sw = iw - 192.0;
        a.g.fill(ix + 112.0, ry + 27.0, sw, 1.0, 0.0, track);
        a.spark(&a.d.drives[i].rh, ix + 112.0, ry + 27.0, sw, 24.0, max, accent, true);
        a.spark(&a.d.drives[i].wh, ix + 112.0, ry + 27.0, sw, 24.0, max, teal, true);
        for (j, (q, c)) in [(rd, accent), (wr, teal)].into_iter().enumerate() {
            let busy = q > 1024.0;
            a.g.text(&n(&rate(q)), ix + iw - 74.0, ry - 1.0 + j as f32 * 15.0, 74.0, 16.0, META, if busy { 600 } else { 400 }, if busy { ink } else { dim }, Al::R);
            if busy { a.g.dot(ix + iw - 73.0, ry + 7.5 + j as f32 * 15.0, 2.0, c); }
        }
    }
}
