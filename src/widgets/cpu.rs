//! Processor: load, speed, a minute of history and every thread.
use super::*;

#[derive(Default)]
pub struct State {}

pub static SPEC: Spec = Spec { id: "cpu", name: "Processor", height, paint, click: no_click, tick: no_tick, data: no_data, settings: no_settings, animated: still };

fn height(_: &App, size: Size, _w: f32) -> f32 { match size { Size::S => 62.0, _ => 92.0 } }
fn paint(a: &mut App, r: R, size: Size) {
    a.card(r);
    let (load, ghz, name) = (a.d.cpu, a.d.ghz, a.d.cpu_name.clone());
    let (ink, ink2, track, accent, amber) = (a.th.ink, a.th.ink2, a.th.track, a.th.accent, a.th.amber);
    let pct = n(&format!("{load:.0}%"));
    let cores = a.d.cores.clone();
    if size == Size::S {
        let x = r.x + 10.0;
        a.g.text(t("Processor"), x, r.y + 8.0, 70.0, 16.0, META, 400, ink2, Al::L);
        a.g.text(&pct, x, r.y + 26.0, 60.0, 26.0, 19.0, 600, if load > 85.0 { amber } else { ink }, Al::L);
        // Up to eight bars: with more threads, neighbours are averaged so the row still fits.
        let k = cores.len().clamp(1, 8);
        let (bx, bw, bh) = (r.x + 68.0, (r.w - 78.0 + 2.5) / k as f32, 34.0);
        for i in 0..k {
            let (s, e) = (i * cores.len() / k, ((i + 1) * cores.len() / k).max(i * cores.len() / k + 1).min(cores.len().max(1)));
            let q = if cores.is_empty() { 0.0 } else { cores[s..e].iter().sum::<f32>() / (e - s) as f32 };
            let (x, w) = (bx + i as f32 * bw, (bw - 2.5).max(1.0));
            a.g.fill(x, r.y + 14.0, w, bh, 2.0, track);
            let f = (q / 100.0 * bh).max(1.5);
            a.g.fill(x, r.y + 14.0 + bh - f, w, f, 2.0, if q > 85.0 { amber } else { accent });
        }
        return;
    }
    let (ix, iw, y) = (r.x + 12.0, r.w - 24.0, r.y);
    a.g.text(t("Processor"), ix, y + 9.0, 90.0, 16.0, BODY, 600, ink, Al::L);
    a.g.text(&pct, ix, y + 27.0, 90.0, 34.0, FIGURE, 600, if load > 85.0 { amber } else { ink }, Al::L);
    a.g.text(&n(&format!("{ghz:.2} GHz")), ix, y + 64.0, 90.0, 18.0, META, 400, ink2, Al::L);
    let (cx, cw) = (ix + 88.0, iw - 88.0);
    a.g.text(&name, cx, y + 9.0, cw, 16.0, META, 400, ink2, Al::R);
    let max = a.d.cpu_h.iter().cloned().fold(12.0, f32::max);
    a.g.fill(cx, y + 56.0, cw, 1.0, 0.0, track);
    a.spark(&a.d.cpu_h, cx, y + 56.0, cw, 27.0, max, accent, true);
    let k = cores.len().max(1);
    let bw = (cw + 2.5) / k as f32;
    for (i, q) in cores.iter().enumerate() {
        let (x, w) = (cx + i as f32 * bw, (bw - 2.5).max(1.0));
        a.g.fill(x, y + 62.0, w, 20.0, 2.0, track);
        let f = (q / 100.0 * 20.0).max(1.5);
        a.g.fill(x, y + 82.0 - f, w, f, 2.0, if *q > 85.0 { amber } else { accent });
    }
    let (mx, my) = a.mouse;
    if !cores.is_empty() && my > y + 58.0 && my < y + r.h && mx >= cx && mx < cx + cw {
        let i = (((mx - cx) / bw) as usize).min(k - 1);
        a.tip(&n(&tf("Thread {0}: {1}%", &[&(i + 1).to_string(), &format!("{:.0}", cores[i])])), cx + (i as f32 + 0.5) * bw, y + 57.0, r);
    }
}
