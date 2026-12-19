//! Processor: load, speed, a minute of history and every thread.
use super::*;

#[derive(Default)]
pub struct State {}

pub static SPEC: Spec = Spec { id: "cpu", name: "Processor", height, paint, click: no_click, tick: no_tick, data: no_data, settings: no_settings, animated: still };

/// Load above this is shown in amber.
const HOT: f32 = 85.0;
fn height(_: &App, size: Size, _w: f32) -> f32 { match size { Size::S => 62.0, Size::M => 92.0, Size::L => 190.0 } }
/// The threads' loads squeezed into at most `k` bars: neighbours are averaged so the row still fits.
pub fn squeeze(cores: &[f32], k: usize) -> Vec<f32> {
    if cores.is_empty() || k == 0 { return vec![]; }
    let k = k.min(cores.len());
    (0..k).map(|i| {
        let (s, e) = (i * cores.len() / k, ((i + 1) * cores.len() / k).max(i * cores.len() / k + 1).min(cores.len()));
        cores.get(s..e).map_or(0.0, |c| c.iter().sum::<f32>() / c.len().max(1) as f32)
    }).collect()
}
/// The average and the highest load over the history. The history starts as a minute of zeros when the dock starts,
/// and a running processor never reads exactly 0, so the leading zeros are not counted: they would pull the average
/// down for the first minute.
pub fn summary<'a>(h: impl IntoIterator<Item = &'a f32>) -> (f32, f32) {
    let (mut sum, mut peak, mut count) = (0.0, 0.0f32, 0usize);
    for &q in h.into_iter().skip_while(|&&q| q == 0.0) { if q.is_finite() { sum += q; peak = peak.max(q); count += 1; } }
    (if count == 0 { 0.0 } else { sum / count as f32 }, peak)
}
/// One bar per thread from `x`, `w` wide, standing on `bottom`, `h` tall; returns the width of one bar's slot.
fn bars(a: &mut App, q: &[f32], x: f32, bottom: f32, w: f32, h: f32) -> f32 {
    let (track, accent, amber) = (a.th.track, a.th.accent, a.th.amber);
    let bw = (w + 2.5) / q.len().max(1) as f32;
    for (i, &v) in q.iter().enumerate() {
        let (bx, w) = (x + i as f32 * bw, (bw - 2.5).max(1.0));
        a.g.fill(bx, bottom - h, w, h, 2.0, track);
        let f = (v / 100.0 * h).clamp(1.5, h);
        a.g.fill(bx, bottom - f, w, f, 2.0, if v > HOT { amber } else { accent });
    }
    bw
}
/// The thread under the pointer, with its load, above the bars.
fn hover(a: &mut App, r: R, cores: &[f32], x: f32, w: f32, top: f32, bw: f32) {
    let (mx, my) = a.mouse;
    let mx = a.g.mx(mx, 0.0);
    if cores.is_empty() || my <= top || my >= r.y + r.h || mx < x || mx >= x + w { return; }
    let i = (((mx - x) / bw).max(0.0) as usize).min(cores.len() - 1);
    let q = cores.get(i).copied().unwrap_or(0.0);
    a.tip(&n(&tf("Thread {0}: {1}%", &[&(i + 1).to_string(), &format!("{q:.0}")])), x + (i as f32 + 0.5) * bw, top - 1.0, r);
}
fn paint(a: &mut App, r: R, size: Size) {
    a.card(r);
    let (load, ghz, name) = (a.d.cpu, a.d.ghz, a.d.cpu_name.clone());
    let (ink, ink2, dim, track, accent, amber) = (a.th.ink, a.th.ink2, a.th.dim, a.th.track, a.th.accent, a.th.amber);
    let pct = n(&format!("{load:.0}%"));
    let cores = a.d.cores.clone();
    if size == Size::S {
        // Label and percent on the leading side, up to eight bars filling the rest.
        let x = r.x + 10.0;
        let label = t("Processor");
        let lw = a.g.width(label, META, 400).max(a.g.width(&pct, 17.0, 600)).clamp(44.0, 76.0);
        a.g.text(label, x, r.y + 11.0, lw + 2.0, 16.0, META, 400, ink2, Al::L);
        a.g.text(&pct, x, r.y + 27.0, lw + 2.0, 24.0, 17.0, 600, if load > HOT { amber } else { ink }, Al::L);
        let bx = x + lw + 9.0;
        let q = squeeze(&cores, 8);
        bars(a, &q, bx, r.y + 46.0, r.x + r.w - 10.0 - bx, 30.0);
        return;
    }
    let (ix, iw, y) = (r.x + 12.0, r.w - 24.0, r.y);
    a.g.text(t("Processor"), ix, y + 9.0, 90.0, 16.0, BODY, 600, ink, Al::L);
    a.g.text(&pct, ix, y + 27.0, 90.0, 34.0, FIGURE, 600, if load > HOT { amber } else { ink }, Al::L);
    a.g.text(&n(&format!("{ghz:.2} GHz")), ix, y + 64.0, 90.0, 18.0, META, 400, ink2, Al::L);
    let (cx, cw) = (ix + 88.0, iw - 88.0);
    a.g.text(&name, cx, y + 9.0, cw, 16.0, META, 400, ink2, Al::R);
    let max = a.d.cpu_h.iter().cloned().fold(12.0, f32::max);
    if size == Size::M {
        a.g.fill(cx, y + 56.0, cw, 1.0, 0.0, track);
        a.spark(&a.d.cpu_h, cx, y + 56.0, cw, 27.0, max, accent, true);
        let bw = bars(a, &cores, cx, y + 82.0, cw, 20.0);
        hover(a, r, &cores, cx, cw, y + 58.0, bw);
        return;
    }
    // Large: the last minute at full width on a 0-100% scale with a middle line, then every thread, taller.
    let (avg, peak) = summary(&a.d.cpu_h);
    a.g.text(&n(&tf("{0} threads", &[&cores.len().to_string()])), cx, y + 30.0, cw, 16.0, META, 400, ink2, Al::R);
    a.g.text(&n(&tf("Average {0}%, peak {1}%", &[&format!("{avg:.0}"), &format!("{peak:.0}")])), cx, y + 47.0, cw, 16.0, META, 400, ink2, Al::R);
    a.g.text(t("Last minute"), cx, y + 64.0, cw, 18.0, META, 400, dim, Al::R);
    let (top, base) = (y + 92.0, y + 140.0);
    a.g.fill(ix, (top + base) / 2.0, iw, 1.0, 0.0, alpha(track, 0.6));
    a.g.fill(ix, base, iw, 1.0, 0.0, track);
    a.spark(&a.d.cpu_h, ix, base, iw, base - top, 100.0, accent, true);
    let bw = bars(a, &cores, ix, y + r.h - 12.0, iw, 28.0);
    hover(a, r, &cores, ix, iw, y + r.h - 42.0, bw);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn threads_squeeze_into_bars() {
        assert_eq!(squeeze(&[], 8), Vec::<f32>::new());
        assert_eq!(squeeze(&[10.0, 20.0], 8), vec![10.0, 20.0]);
        assert_eq!(squeeze(&[10.0, 30.0, 50.0, 70.0], 2), vec![20.0, 60.0]);
        let q = squeeze(&[50.0; 24], 8);
        assert_eq!(q.len(), 8);
        assert!(q.iter().all(|&v| v == 50.0));
        assert_eq!(squeeze(&[1.0, 2.0, 3.0], 2).len(), 2);
    }
    #[test]
    fn minute_summary() {
        assert_eq!(summary(&[]), (0.0, 0.0));
        assert_eq!(summary(&[10.0, 30.0, f32::NAN]), (20.0, 30.0));
        // Just after the dock starts, only the readings taken so far count; a later idle 0 still does.
        assert_eq!(summary(&[0.0, 0.0, 0.0, 12.0, 0.0, 24.0]), (12.0, 24.0));
        assert_eq!(summary(&[0.0; 60]), (0.0, 0.0));
    }
}
