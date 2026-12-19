//! Running apps, sorted by processor or memory use. An app can be ended in two clicks.
use super::*;
use crate::data::protected;
use crate::sys::describe;
use crate::ui::bytes;

#[derive(Default)]
pub struct State {}

pub static SPEC: Spec = Spec { id: "apps", name: "Apps", height, paint, click: no_click, tick: no_tick, data: no_data, settings: no_settings, animated: still };

pub const ROW: f32 = 25.0;
/// A process name as a fallback label: "chrome.exe" becomes "chrome".
pub fn plain(name: &str) -> String { let l = name.len(); if l > 4 && name.get(l - 4..).is_some_and(|e| e.eq_ignore_ascii_case(".exe")) { name.get(..l - 4).unwrap_or(name).to_string() } else { name.to_string() } }
fn height(_: &App, size: Size, _w: f32) -> f32 { match size { Size::S => 62.0, Size::M => 36.0 + 8.0 * ROW, Size::L => 36.0 + 14.0 * ROW } }
fn paint(a: &mut App, r: R, size: Size) {
    a.card(r);
    let (ink, ink2, dim, accent, violet, amber, red, hover) = (a.th.ink, a.th.ink2, a.th.dim, a.th.accent, a.th.violet, a.th.amber, a.th.red, a.th.hover);
    let by_mem = a.d.by_mem;
    if size == Size::S {
        // The two busiest apps, by whichever order the full list uses, with the names people know them by.
        let x = r.x + 10.0;
        a.g.text(t("Apps"), x, r.y + 7.0, r.w - 20.0, 16.0, META, 400, ink2, Al::L);
        let px = (16.0 * a.g.scale).round() as i32;
        let top: Vec<_> = a.d.groups.iter().take(2).cloned().collect();
        let mut budget = 1;
        for (i, g) in top.into_iter().enumerate() {
            let key = g.name.to_lowercase();
            // One look-up per frame at most, as the full list does a few at a time, so no frame stalls.
            if !a.names.contains_key(&key) && budget > 0 {
                budget -= 1;
                if let Some(&pid) = g.pids.first() {
                    let (name, ic) = describe(pid, &g.name, px);
                    let bmp = ic.and_then(|p| a.g.bitmap(&p, px as u32));
                    a.names.insert(key.clone(), (name, bmp));
                }
            }
            let (name, icon) = a.names.get(&key).cloned().unwrap_or_else(|| (plain(&g.name), None));
            let val = if by_mem { bytes(g.mem) } else { format!("{:.1}%", g.cpu) };
            let ry = r.y + 23.0 + i as f32 * 17.0;
            match icon { Some(b) => a.g.image(&b, x, ry + 2.5, 12.0), None => a.g.icon('\u{E950}', x, ry, 12.0, 17.0, 10.0, dim) }
            let vw = a.g.width(&n(&val), META, 400).min(56.0);
            a.g.text(&name, x + 17.0, ry, r.w - 20.0 - 17.0 - vw - 6.0, 17.0, META, 600, ink, Al::L);
            a.g.text(&n(&val), r.x + r.w - 10.0 - vw - 2.0, ry, vw + 2.0, 17.0, META, 400, ink2, Al::R);
        }
        return;
    }
    let (ix, iw, y, h) = (r.x + 12.0, r.w - 24.0, r.y, r.h);
    let (cpu_r, mem_r) = (ix + iw - 81.0, ix + iw - 22.0);
    let count: usize = a.d.groups.iter().map(|g| g.pids.len()).sum();
    a.g.text(t("Apps"), ix, y + 8.0, 60.0, 18.0, BODY, 600, ink, Al::L);
    let tw = a.g.width(t("Apps"), BODY, 600);
    a.g.text(&n(&tf("{0} processes", &[&count.to_string()])), ix + tw + 8.0, y + 8.0, 100.0, 18.0, META, 400, ink2, Al::L);
    for (by, l, rx) in [(false, t("CPU"), cpu_r), (true, t("Memory"), mem_r)] {
        let on = by_mem == by;
        let tw = a.g.width(l, META, 600);
        let hot = a.zone(rx - tw - 14.0, y + 5.0, tw + 20.0, 22.0, Act::Sort(by));
        a.g.text(l, rx - 70.0, y + 8.0, 70.0, 18.0, META, 600, if on || hot { ink } else { ink2 }, Al::R);
        if on { a.g.fill(rx - tw, y + 25.0, tw, 2.0, 1.0, if by { violet } else { accent }); }
    }
    let (top, lh) = (y + 30.0, h - 36.0);
    let row = lh / (lh / ROW).floor().max(1.0); // stretch rows slightly so the last one is never cut off
    a.list = (r.x, top, r.w, lh);
    let len = a.d.groups.len() as f32 * row;
    a.scroll = a.scroll.clamp(0.0, (len - lh).max(0.0));
    let (ct, cb) = (top.max(a.view.0), (top + lh).min(a.view.1));
    if cb <= ct { return; }
    a.g.clip(r.x, ct, r.w, cb - ct);
    let first = (a.scroll / row) as usize;
    let last = (first + (lh / row) as usize + 2).min(a.d.groups.len());
    let peak = a.d.groups.iter().map(|g| if by_mem { g.mem as f32 } else { g.cpu }).fold(if by_mem { 1.0 } else { 4.0 }, f32::max);
    let px = (16.0 * a.g.scale).round() as i32;
    let mut budget = 5; // names and icons load a few at a time so no frame stalls
    for i in first..last {
        let Some(g) = a.d.groups.get(i).cloned() else { break };
        let ry = top + i as f32 * row - a.scroll;
        let key = g.name.to_lowercase();
        if let (false, true, Some(&pid)) = (a.names.contains_key(&key), budget > 0, g.pids.first()) {
            budget -= 1;
            let (name, ic) = describe(pid, &g.name, px);
            let bmp = ic.and_then(|p| a.g.bitmap(&p, px as u32));
            a.names.insert(key.clone(), (name, bmp));
        }
        let (name, icon) = a.names.get(&key).cloned().unwrap_or_else(|| (plain(&g.name), None));
        let (zt, zb) = (ry.max(ct), (ry + row).min(cb));
        if a.confirm.as_deref() == Some(&g.name) {
            a.g.fill(r.x + 5.0, ry + 0.5, r.w - 10.0, row - 1.0, 6.0, 0xFF3A2023);
            a.g.text(&tf("End {0}?", &[&name]), ix, ry, iw - 130.0, row, BODY, 600, 0xFFF3F6F9, Al::L);
            for (l, bx, act, c) in [(t("Cancel"), ix + iw - 60.0, Act::Cancel, 0xFF4A3437), (t("End"), ix + iw - 122.0, Act::Kill(g.name.clone()), 0xFFC93F38)] {
                let hot = zb > zt && a.zone(bx, zt, 56.0, zb - zt, act);
                a.g.fill(bx, ry + 2.5, 56.0, row - 5.0, 5.0, if hot { mix(c, !0, 0.15) } else { c });
                a.g.text(l, bx, ry + 2.0, 56.0, row - 5.0, META, 600, 0xFFF3F6F9, Al::C);
            }
            continue;
        }
        let (mx, my) = a.mouse;
        let over = my >= zt && my < zb && mx > r.x && mx < r.x + r.w;
        let share = if by_mem { g.mem as f32 } else { g.cpu } / peak;
        a.g.fill(r.x + 5.0, ry + 1.0, (r.w - 36.0) * share, row - 2.0, 5.0, alpha(if by_mem { violet } else { accent }, 0.14));
        if over { a.g.fill(r.x + 5.0, ry + 1.0, r.w - 10.0, row - 2.0, 5.0, hover); }
        match icon { Some(b) => a.g.image(&b, ix, ry + (row - 16.0) / 2.0, 16.0), None => a.g.icon('\u{E950}', ix, ry, 16.0, row, 13.0, dim) }
        let many = if g.pids.len() > 1 { n(&g.pids.len().to_string()) } else { String::new() };
        let mw = if many.is_empty() { 0.0 } else { a.g.width(&many, META, 400) + 5.0 };
        let nw = a.g.width(&name, BODY, 400).min(iw - 145.0 - mw);
        a.g.text(&name, ix + 23.0, ry, nw + 1.0, row, BODY, 400, ink, Al::L);
        if mw > 0.0 { a.g.text(&many, ix + 23.0 + nw + 5.0, ry, mw + 2.0, row, META, 400, ink2, Al::L); }
        a.g.text(&n(&format!("{:.1}%", g.cpu)), cpu_r - 41.0, ry, 41.0, row, BODY, if by_mem { 400 } else { 600 }, if g.cpu < 0.05 { dim } else if g.cpu > 50.0 { amber } else { ink }, Al::R);
        a.g.text(&n(&bytes(g.mem)), mem_r - 64.0, ry, 64.0, row, BODY, if by_mem { 600 } else { 400 }, ink, Al::R);
        if !protected(&g.name) && zb > zt {
            let hot = a.zone(mem_r + 4.0, zt, 24.0, zb - zt, Act::Ask(g.name.clone()));
            if hot { a.g.fill(mem_r + 6.0, ry + 2.5, 20.0, 20.0, 5.0, red); }
            a.g.icon('\u{E711}', mem_r + 6.0, ry + 2.5, 20.0, 20.0, 9.0, if hot { 0xFFF3F6F9 } else if over { ink2 } else { dim });
        }
    }
    a.g.unclip();
    if len > lh { let bar = (lh / len * lh).max(24.0); a.g.fill(r.x + r.w - 4.0, top + (lh - bar) * a.scroll / (len - lh), 2.0, bar, 1.0, alpha(ink, 0.33)); }
    if let Some((msg, _)) = a.note.clone() {
        a.g.fill(r.x + 8.0, y + h - 34.0, r.w - 16.0, 27.0, 7.0, 0xFF4A3A14);
        a.g.text(&msg, ix + 2.0, y + h - 34.0, iw - 4.0, 27.0, META, 600, 0xFFF3F6F9, Al::L);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn plain_names() {
        assert_eq!(super::plain("chrome.exe"), "chrome");
        assert_eq!(super::plain("Code.EXE"), "Code");
        assert_eq!(super::plain(".exe"), ".exe");
        assert_eq!(super::plain("System"), "System");
        assert_eq!(super::plain("é.exe"), "é");
    }
}
