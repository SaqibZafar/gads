//! Everything the dock draws, and the clickable zones it leaves behind.
use crate::data::{protected, Hist};
use crate::gfx::*;
use crate::prayer;
use crate::sys::{describe, Look, Mode, ACCENTS, COLORS, FONTS, FONT_NAMES, SECTIONS};
use crate::{App, Note};

#[derive(Clone, PartialEq, Debug)]
pub enum Act { Menu, Settings, Sort(bool), Ask(String), Kill(String), Cancel, PublicIp, Mode(Mode), Look(Look), Tint(i32), Edge(bool), Monitor, Section(usize), City, Country, Locate(bool), Relocate, LocSettings, Method, School, Adjust(usize, i32), ResetAdjust, Hijri(i32), Font, ClockCol(usize), DateCol(usize), Accent(usize), H24, Secs, ResetSettings, Azan, Alert(usize), Sound, TestNote, Low, Auto, Install, Uninstall, Quit, Profile(usize), Repo }

pub const WIDTH: f32 = 320.0;
pub const HEAD: f32 = 80.0;
// Type roles: one family, six sizes.
const META: f32 = 11.5;
const BODY: f32 = 12.5;
const VALUE: f32 = 14.0;
const TITLE: f32 = 18.0;
const FIGURE: f32 = 29.0;
const CLOCK: f32 = 52.0;
const GAP: f32 = 6.0;
const X: f32 = 8.0; // card left
const W: f32 = WIDTH - 2.0 * X;
const IX: f32 = X + 12.0; // content left
const IW: f32 = W - 24.0;
const ROW: f32 = 25.0;

const INK: Argb = 0xFFF3F6F9;
const TRACK: Argb = 0x1CFFFFFF;
const VIOLET: Argb = 0xFFA78BFA;
const TEAL: Argb = 0xFF35B88F;
const AMBER: Argb = 0xFFF0B429;
const RED: Argb = 0xFFE5534B;

pub fn rate(b: f32) -> String {
    let k = b / 1024.0;
    if k < 10.0 { format!("{k:.1} KB/s") } else if k < 1000.0 { format!("{k:.0} KB/s") } else if k < 10240.0 { format!("{:.1} MB/s", k / 1024.0) } else { format!("{:.0} MB/s", k / 1024.0) }
}
pub fn bytes(b: u64) -> String {
    let m = b as f64 / 1048576.0;
    if m < 1000.0 { format!("{m:.0} MB") } else if m < 102400.0 { format!("{:.1} GB", m / 1024.0) } else if m < 1024000.0 { format!("{:.0} GB", m / 1024.0) } else { format!("{:.1} TB", m / 1048576.0) }
}
fn span(m: f64) -> String {
    let m = m.max(0.0).ceil() as i64;
    if m >= 60 { format!("{} h {} min", m / 60, m % 60) } else { format!("{m} min") }
}

impl App {
    /// A time of day in the chosen clock style, without AM/PM: "3:25" or "15:25".
    pub fn hm(&self, m: f64) -> String {
        if self.cfg.h24 { let m = (m as i64).rem_euclid(1440); format!("{:02}:{:02}", m / 60, m % 60) } else { prayer::clock(m) }
    }
    /// The same with AM/PM where the clock uses it: "3:25 PM" or "15:25".
    pub fn hm_full(&self, m: f64) -> String {
        if self.cfg.h24 { self.hm(m) } else { format!("{} {}", prayer::clock(m), if (m as i64).rem_euclid(1440) < 720 { "AM" } else { "PM" }) }
    }
    fn link(&self) -> Argb { mix(self.blue, 0xFFFFFFFF, 0.45) }
    fn zone(&mut self, x: f32, y: f32, w: f32, h: f32, a: Act) -> bool {
        let hot = self.hover.as_ref() == Some(&a);
        self.zones.push((x, y, w, h, a));
        hot
    }
    /// How dark the glass is. The middle step keeps text readable even over a white wallpaper.
    fn glass(&self) -> f32 { match self.cfg.look { Look::Solid => 1.0, Look::Frosted => [0.50, 0.64, 0.80][self.cfg.tint as usize], Look::Clear => [0.50, 0.64, 0.80][self.cfg.tint as usize] + if self.cfg.mode == Mode::Window { 0.18 } else { 0.0 } } }
    fn card(&mut self, y: f32, h: f32) {
        self.cards.push((y, h));
        let solid = self.cfg.look == Look::Solid;
        let c = match (self.cfg.mode == Mode::Desktop, solid) { (true, true) => 0xF5171D25, (true, false) => alpha(0xFF0F141B, self.glass()), (_, true) => 0xFF1B2129, _ => 0x10FFFFFF };
        self.g.fill(X, y, W, h, 10.0, c);
        self.g.stroke(X, y, W, h, 10.0, if solid { 0x10FFFFFF } else { 0x1EFFFFFF }, 1.0);
    }
    /// `up` draws above the baseline, `!up` mirrors below it.
    fn spark(&self, h: &Hist, x: f32, base: f32, w: f32, ht: f32, max: f32, c: Argb, up: bool) {
        let n = (h.len() - 1) as f32;
        let p: Vec<_> = h.iter().enumerate().map(|(i, q)| { let d = (q / max).min(1.0) * ht; v(x + i as f32 / n * w, if up { base - d } else { base + d }) }).collect();
        self.g.line(&p, c, 1.4, Some(base));
    }

    pub fn paint(&mut self, h: f32) {
        self.zones.clear();
        self.cards.clear();
        self.blue = ACCENTS[self.cfg.accent].1;
        self.g.set_family(FONTS[self.cfg.font]);
        let glass = self.cfg.look != Look::Solid;
        (self.ink2, self.dim) = if glass { (0xFFC6D0DB, 0xFF9DA9B7) } else { (0xFFA9B4C1, 0xFF7C8897) };
        self.g.shadow = glass && (self.cfg.look == Look::Clear || self.cfg.tint == 0);
        if self.cfg.mode != Mode::Desktop {
            let r = if self.cfg.mode == Mode::Window { 8.0 } else { 0.0 };
            let a = self.glass();
            self.g.grad(0.0, 0.0, WIDTH, h, r, alpha(0xFF12171E, a), alpha(0xFF0D1116, a), false);
            if r > 0.0 { self.g.stroke(0.0, 0.0, WIDTH, h, r, if glass { 0x38FFFFFF } else { 0xFF36404C }, 1.0); }
            else { self.g.fill(if self.cfg.right { 0.0 } else { WIDTH - 1.0 }, 0.0, 1.0, h, 0.0, 0x1CFFFFFF); }
        } else { self.card(4.0, HEAD - 10.0); }
        self.header();
        self.g.clip(0.0, HEAD, WIDTH, h - HEAD);
        // Content scrolled under the header must not be clickable there.
        let keep = self.zones.len();
        if self.settings { self.settings_page(h) } else { self.page(h) }
        for z in &mut self.zones[keep..] { if z.1 < HEAD { z.3 -= HEAD - z.1; z.1 = HEAD; } }
        self.g.unclip();
        if self.snap {
            self.g.fill(0.0, 0.0, WIDTH, h, 12.0, 0x334F9EF5);
            self.g.stroke(0.0, 0.0, WIDTH, h, 12.0, self.blue, 2.0);
            self.g.fill(70.0, h / 2.0 - 18.0, 180.0, 36.0, 18.0, self.blue);
            self.g.text("Release to pin here", 70.0, h / 2.0 - 18.0, 180.0, 36.0, VALUE, 600, 0xFF08121F, Al::C);
        }
    }

    fn header(&mut self) {
        let t = self.hm(self.now);
        let col = COLORS[self.cfg.clock_col].1;
        let tw = self.g.width(&t, CLOCK, 500);
        self.g.text(&t, 16.0, 6.0, tw + 6.0, 64.0, CLOCK, 500, col, Al::L);
        if self.cfg.secs {
            let s = ((self.now * 60.0).floor() as i64).rem_euclid(60);
            self.g.text(&format!("{s:02}"), 16.0 + tw + 4.0, 23.0, 26.0, 18.0, BODY, 600, alpha(col, 0.8), Al::L);
        }
        if !self.cfg.h24 { self.g.text(if self.now < 720.0 { "AM" } else { "PM" }, 16.0 + tw + 4.0, 43.0, 26.0, 18.0, BODY, 500, self.ink2, Al::L); }
        let (d, hj) = (self.date_text.clone(), prayer::hijri(self.date, self.cfg.hijri));
        let (dx, dw) = (WIDTH - 134.0, 116.0);
        self.g.text(&d, dx, 37.0, dw, 17.0, BODY, 600, COLORS[self.cfg.date_col].1, Al::R);
        self.g.text(&hj, dx, 53.0, dw, 16.0, META, 400, self.ink2, Al::R);
        let m = match self.cfg.mode { Mode::Pinned => '\u{E718}', Mode::Desktop => '\u{E7F4}', Mode::Window => '\u{E8A7}' };
        for (i, (c, a)) in [(m, Act::Menu), (if self.settings { '\u{E711}' } else { '\u{E713}' }, Act::Settings)].into_iter().enumerate() {
            let bx = WIDTH - 72.0 + i as f32 * 30.0;
            let hot = self.zone(bx, 7.0, 28.0, 28.0, a);
            if hot { self.g.fill(bx, 7.0, 28.0, 28.0, 6.0, 0x24FFFFFF); }
            self.g.icon(c, bx, 7.0, 28.0, 28.0, 14.0, if hot { INK } else { self.ink2 });
        }
    }

    fn page(&mut self, h: f32) {
        let s = self.cfg.show;
        let gpu = s[3] && self.d.gpu.is_some();
        let nd = self.d.drives.len() as f32;
        let hs = [108.0, 92.0, 58.0, 94.0, 32.0 + nd * 37.0]; // prayer, processor, memory + graphics, network, drives
        let on = [s[0], s[1], s[2] || gpu, s[5], s[6]];
        let fixed: f32 = hs.iter().zip(on).filter(|x| x.1).map(|x| x.0 + GAP).sum();
        let room = h - HEAD - fixed - 2.0 - GAP;
        // The app list takes whatever height is left, so no space goes unused.
        let max = if self.cfg.mode == Mode::Desktop { 36.0 + 10.0 * ROW } else { 1e4 };
        let apps = if s[4] { room.clamp(36.0 + 5.0 * ROW, max) } else { 0.0 };
        let total = fixed + apps + GAP + 2.0;
        self.page_max = (total - (h - HEAD)).max(0.0);
        self.page_scroll = self.page_scroll.clamp(0.0, self.page_max);
        let mut y = HEAD - self.page_scroll;
        if on[0] { self.prayer(y, hs[0]); y += hs[0] + GAP; }
        if on[1] { self.cpu(y, hs[1]); y += hs[1] + GAP; }
        if on[2] { self.mem(y, hs[2], s[2], gpu); y += hs[2] + GAP; }
        if s[4] { self.apps(y, apps, h); y += apps + GAP; }
        if on[3] { self.net(y, hs[3]); y += hs[3] + GAP; }
        if on[4] { self.disks(y, hs[4]); }
    }

    fn prayer(&mut self, y: f32, h: f32) {
        let p = self.prayers;
        let now = self.now;
        let nx = (0..6).filter(|&i| i != 1).find(|&i| p[i] > now);
        let (i, left, at) = match nx { Some(i) => (i, p[i] - now, p[i]), None => (0, self.fajr_next + 1440.0 - now, self.fajr_next) };
        // Background follows the real sky between the day's own prayer times.
        let sky: [(f64, Argb, Argb); 11] = [
            (0.0, 0xFF131A38, 0xFF1F2850), (p[0] - 20.0, 0xFF18204A, 0xFF2E3468), (p[0] + 45.0, 0xFF2E3A72, 0xFF74567E), (p[1], 0xFF3F558F, 0xFFA5654E),
            (p[1] + 80.0, 0xFF2A5C94, 0xFF3F76A6), (p[2], 0xFF215A94, 0xFF3574AB), (p[3], 0xFF2F5A86, 0xFF66696F), (p[4], 0xFF3C3A74, 0xFFA5543F),
            (p[4] + 45.0, 0xFF292E63, 0xFF684466), (p[5], 0xFF1B2350, 0xFF373A70), (1440.0, 0xFF131A38, 0xFF1F2850)];
        let k = sky.iter().position(|s| s.0 > now).unwrap_or(10).max(1);
        let (a, b) = (sky[k - 1], sky[k]);
        let t = ((now - a.0) / (b.0 - a.0).max(1.0)) as f32;
        self.cards.push((y, h));
        let o = if self.cfg.look == Look::Solid { 1.0 } else { 0.84 };
        self.g.grad(X, y, W, h, 10.0, alpha(mix(a.1, b.1, t), o), alpha(mix(a.2, b.2, t), o), false);
        self.g.stroke(X, y, W, h, 10.0, 0x1CFFFFFF, 1.0);
        self.g.text(&format!("{} in {}", prayer::NAMES[i], span(left)), IX, y + 9.0, 182.0, 24.0, TITLE, 600, INK, Al::L);
        self.g.text(&format!("Azan {}, {}", self.hm_full(at), self.cfg.place), IX, y + 33.0, 170.0, 16.0, META, 400, 0xDDFFFFFF, Al::L);
        // Sun path
        let (ax, aw, ay) = (IX + 184.0, IW - 184.0, y + 32.0);
        let half = ((p[4] - p[1]) / 1440.0 * std::f64::consts::PI).cos();
        let sy = |m: f64| ay - (((m - p[2]) / 1440.0 * std::f64::consts::TAU).cos() - half) as f32 * 17.0;
        let sx = |m: f64| ax + (m / 1440.0) as f32 * aw;
        self.g.fill(ax, ay, aw, 1.0, 0.0, 0x44FFFFFF);
        let path: Vec<_> = (0..=48).map(|i| v(sx(i as f64 * 30.0), sy(i as f64 * 30.0))).collect();
        self.g.line(&path, 0x99FFFFFF, 1.3, None);
        let (cx, cy) = (sx(now), sy(now));
        let day = now > p[1] && now < p[4];
        self.g.dot(cx, cy, 8.0, 0x2EFFFFFF);
        self.g.dot(cx, cy, 4.5, if day { 0xFFFFDF9A } else { 0xFFE3E9FF });
        let cw = (IW + 8.0) / 6.0;
        for j in 0..6 {
            let x = IX - 4.0 + j as f32 * cw;
            let on = j == i;
            if on { self.g.fill(x, y + 60.0, cw, 39.0, 7.0, 0xFFFFFFFF); }
            let past = nx.is_some() && p[j] < now;
            self.g.text(prayer::NAMES[j], x, y + 63.0, cw, 15.0, META, if on { 600 } else { 400 }, if on { 0xFF2A3058 } else { 0xDDFFFFFF }, Al::C);
            self.g.text(&self.hm(p[j]), x, y + 78.0, cw, 18.0, VALUE, 600, if on { 0xFF151B3D } else if past { 0xC8FFFFFF } else { INK }, Al::C);
        }
    }

    fn cpu(&mut self, y: f32, h: f32) {
        self.card(y, h);
        let (load, ghz, name) = (self.d.cpu, self.d.ghz, self.d.cpu_name.clone());
        self.g.text("Processor", IX, y + 9.0, 90.0, 16.0, BODY, 600, INK, Al::L);
        self.g.text(&format!("{load:.0}%"), IX, y + 27.0, 90.0, 34.0, FIGURE, 600, if load > 85.0 { AMBER } else { INK }, Al::L);
        self.g.text(&format!("{ghz:.2} GHz"), IX, y + 64.0, 90.0, 18.0, META, 400, self.ink2, Al::L);
        let (cx, cw) = (IX + 88.0, IW - 88.0);
        self.g.text(&name, cx, y + 9.0, cw, 16.0, META, 400, self.ink2, Al::R);
        let max = self.d.cpu_h.iter().cloned().fold(12.0, f32::max);
        self.g.fill(cx, y + 56.0, cw, 1.0, 0.0, TRACK);
        self.spark(&self.d.cpu_h, cx, y + 56.0, cw, 27.0, max, self.blue, true);
        let n = self.d.cores.len().max(1);
        let bw = (cw + 2.5) / n as f32;
        for i in 0..self.d.cores.len() {
            let q = self.d.cores[i];
            let (x, w) = (cx + i as f32 * bw, (bw - 2.5).max(1.0));
            self.g.fill(x, y + 62.0, w, 20.0, 2.0, TRACK);
            let f = (q / 100.0 * 20.0).max(1.5);
            self.g.fill(x, y + 82.0 - f, w, f, 2.0, if q > 85.0 { AMBER } else { self.blue });
        }
        let (mx, my) = self.mouse;
        if my > y + 58.0 && my < y + h && mx >= cx && mx < cx + cw {
            let i = (((mx - cx) / bw) as usize).min(n - 1);
            let q = self.d.cores[i];
            self.tip(&format!("Thread {}: {:.0}%", i + 1, q), cx + (i as f32 + 0.5) * bw, y + 57.0);
        }
    }
    fn tip(&mut self, s: &str, cx: f32, bottom: f32) {
        let w = self.g.width(s, META, 600) + 14.0;
        let x = (cx - w / 2.0).clamp(X + 2.0, X + W - w - 2.0);
        self.g.fill(x, bottom - 21.0, w, 20.0, 5.0, 0xFF080B0F);
        self.g.stroke(x, bottom - 21.0, w, 20.0, 5.0, 0xFF3A4552, 1.0);
        self.g.text(s, x, bottom - 21.0, w, 20.0, META, 600, INK, Al::C);
    }

    fn mem(&mut self, y: f32, h: f32, mem: bool, gpu: bool) {
        self.card(y, h);
        let (pct, used, total) = (self.d.mem_pct, self.d.mem_used, self.d.mem_total);
        let g = self.d.gpu.as_ref().map(|g| (g.load, g.deg)).unwrap_or_default();
        let mut items = vec![];
        if mem { items.push(("Memory", pct, format!("{:.1} of {:.0} GB", used as f64 / 1073741824.0, total as f64 / 1073741824.0), VIOLET)); }
        if gpu { items.push(("Graphics", g.0, if g.1 > 0 { format!("{} \u{B0}C", g.1) } else { "Load".into() }, TEAL)); }
        let mut x = IX;
        for (n, p, sub, c) in items {
            self.g.ring(x + 18.0, y + h / 2.0, 15.5, 4.5, p, TRACK, if p > 88.0 { AMBER } else { c });
            self.g.text(&format!("{p:.0}"), x, y + h / 2.0 - 9.5, 36.0, 18.0, META, 600, INK, Al::C);
            self.g.text(n, x + 44.0, y + 12.0, 94.0, 17.0, BODY, 600, INK, Al::L);
            self.g.text(&sub, x + 44.0, y + 29.0, 94.0, 17.0, META, 400, self.ink2, Al::L);
            x += IW / 2.0 + 8.0;
        }
    }

    fn apps(&mut self, y: f32, h: f32, view: f32) {
        self.card(y, h);
        let (cpu_r, mem_r) = (IX + 199.0, IX + 258.0);
        let n: usize = self.d.groups.iter().map(|g| g.pids.len()).sum();
        self.g.text("Apps", IX, y + 8.0, 40.0, 18.0, BODY, 600, INK, Al::L);
        self.g.text(&format!("{n} processes"), IX + 38.0, y + 8.0, 100.0, 18.0, META, 400, self.ink2, Al::L);
        for (by, l, r) in [(false, "CPU", cpu_r), (true, "Memory", mem_r)] {
            let on = self.d.by_mem == by;
            let tw = self.g.width(l, META, 600);
            let hot = self.zone(r - tw - 14.0, y + 5.0, tw + 20.0, 22.0, Act::Sort(by));
            self.g.text(l, r - 70.0, y + 8.0, 70.0, 18.0, META, 600, if on || hot { INK } else { self.ink2 }, Al::R);
            if on { self.g.fill(r - tw, y + 25.0, tw, 2.0, 1.0, if by { VIOLET } else { self.blue }); }
        }
        let (top, lh) = (y + 30.0, h - 36.0);
        let row = lh / (lh / ROW).floor().max(1.0); // stretch rows slightly so the last one is never cut off
        self.list = (top, lh);
        let len = self.d.groups.len() as f32 * row;
        self.scroll = self.scroll.clamp(0.0, (len - lh).max(0.0));
        let (ct, cb) = (top.max(HEAD), (top + lh).min(view));
        if cb <= ct { return; }
        self.g.clip(X, ct, W, cb - ct);
        let first = (self.scroll / row) as usize;
        let last = (first + (lh / row) as usize + 2).min(self.d.groups.len());
        let by_mem = self.d.by_mem;
        let peak = self.d.groups.iter().map(|g| if by_mem { g.mem as f32 } else { g.cpu }).fold(if by_mem { 1.0 } else { 4.0 }, f32::max);
        let px = (16.0 * self.g.scale).round() as i32;
        let mut budget = 5; // names and icons load a few at a time so no frame stalls
        for i in first..last {
            let g = self.d.groups[i].clone();
            let ry = top + i as f32 * row - self.scroll;
            let key = g.name.to_lowercase();
            if !self.names.contains_key(&key) && budget > 0 {
                budget -= 1;
                let (n, ic) = describe(g.pids[0], &g.name, px);
                let bmp = ic.and_then(|p| self.g.bitmap(&p, px as u32));
                self.names.insert(key.clone(), (n, bmp));
            }
            let (name, icon) = self.names.get(&key).cloned().unwrap_or((g.name.trim_end_matches(".exe").into(), None));
            let (zt, zb) = (ry.max(ct), (ry + row).min(cb));
            if self.confirm.as_deref() == Some(&g.name) {
                self.g.fill(X + 5.0, ry + 0.5, W - 10.0, row - 1.0, 6.0, 0xFF3A2023);
                self.g.text(&format!("End {name}?"), IX, ry, 150.0, row, BODY, 600, INK, Al::L);
                for (l, bx, a, c) in [("Cancel", IX + 220.0, Act::Cancel, 0xFF4A3437), ("End", IX + 158.0, Act::Kill(g.name.clone()), 0xFFC93F38)] {
                    let hot = zb > zt && self.zone(bx, zt, 56.0, zb - zt, a);
                    self.g.fill(bx, ry + 2.5, 56.0, row - 5.0, 5.0, if hot { mix(c, !0, 0.15) } else { c });
                    self.g.text(l, bx, ry + 2.0, 56.0, row - 5.0, META, 600, INK, Al::C);
                }
                continue;
            }
            let (mx, my) = self.mouse;
            let over = my >= zt && my < zb && mx > X && mx < X + W;
            let share = if by_mem { g.mem as f32 } else { g.cpu } / peak;
            self.g.fill(X + 5.0, ry + 1.0, (W - 36.0) * share, row - 2.0, 5.0, alpha(if by_mem { VIOLET } else { self.blue }, 0.14));
            if over { self.g.fill(X + 5.0, ry + 1.0, W - 10.0, row - 2.0, 5.0, 0x12FFFFFF); }
            match icon { Some(b) => self.g.image(&b, IX, ry + (row - 16.0) / 2.0, 16.0), None => self.g.icon('\u{E950}', IX, ry, 16.0, row, 13.0, self.dim) }
            let many = if g.pids.len() > 1 { g.pids.len().to_string() } else { String::new() };
            let mw = if many.is_empty() { 0.0 } else { self.g.width(&many, META, 400) + 5.0 };
            let nw = self.g.width(&name, BODY, 400).min(135.0 - mw);
            self.g.text(&name, IX + 23.0, ry, nw + 1.0, row, BODY, 400, INK, Al::L);
            if mw > 0.0 { self.g.text(&many, IX + 23.0 + nw + 5.0, ry, mw + 2.0, row, META, 400, self.ink2, Al::L); }
            self.g.text(&format!("{:.1}%", g.cpu), cpu_r - 41.0, ry, 41.0, row, BODY, if by_mem { 400 } else { 600 }, if g.cpu < 0.05 { self.dim } else if g.cpu > 50.0 { AMBER } else { INK }, Al::R);
            self.g.text(&bytes(g.mem), mem_r - 64.0, ry, 64.0, row, BODY, if by_mem { 600 } else { 400 }, INK, Al::R);
            if !protected(&g.name) && zb > zt {
                let hot = self.zone(mem_r + 4.0, zt, 24.0, zb - zt, Act::Ask(g.name.clone()));
                if hot { self.g.fill(mem_r + 6.0, ry + 2.5, 20.0, 20.0, 5.0, RED); }
                self.g.icon('\u{E711}', mem_r + 6.0, ry + 2.5, 20.0, 20.0, 9.0, if hot { INK } else if over { self.ink2 } else { self.dim });
            }
        }
        self.g.unclip();
        if len > lh { let t = (lh / len * lh).max(24.0); self.g.fill(X + W - 4.0, top + (lh - t) * self.scroll / (len - lh), 2.0, t, 1.0, 0x55FFFFFF); }
        if let Some((n, _)) = self.note.clone() {
            self.g.fill(X + 8.0, y + h - 34.0, W - 16.0, 27.0, 7.0, 0xFF4A3A14);
            self.g.text(&n, IX + 2.0, y + h - 34.0, IW - 4.0, 27.0, META, 600, INK, Al::L);
        }
    }

    fn net(&mut self, y: f32, h: f32) {
        self.card(y, h);
        let (dn, up, sess, ip) = (self.d.down, self.d.up, self.d.sess, self.d.ip.clone());
        self.g.text("Network", IX, y + 8.0, 90.0, 16.0, BODY, 600, INK, Al::L);
        if !self.d.online { self.g.text("No connection", IX + 100.0, y + 8.0, IW - 100.0, 16.0, META, 600, AMBER, Al::R); }
        else { self.g.text(&format!("{} down, {} up", bytes(sess.0), bytes(sess.1)), IX + 80.0, y + 8.0, IW - 80.0, 16.0, META, 400, self.ink2, Al::R); }
        for (i, (c, col, r)) in [('\u{E74B}', self.blue, dn), ('\u{E74A}', TEAL, up)].into_iter().enumerate() {
            let ry = y + 27.0 + i as f32 * 20.0;
            self.g.icon(c, IX - 1.0, ry, 14.0, 20.0, 11.0, col);
            self.g.text(&rate(r), IX + 18.0, ry, 80.0, 20.0, VALUE, 600, INK, Al::L);
        }
        let (cx, cw, b) = (IX + 104.0, IW - 104.0, y + 47.0);
        let max = self.d.dh.iter().chain(&self.d.uh).cloned().fold(32768.0, f32::max);
        self.spark(&self.d.dh, cx, b, cw, 18.0, max, self.blue, true);
        self.spark(&self.d.uh, cx, b, cw, 18.0, max, TEAL, false);
        self.g.fill(cx, b - 0.5, cw, 1.0, 0.0, 0xFF3A4552);
        self.g.text(&ip, IX, y + 70.0, 130.0, 16.0, META, 400, self.ink2, Al::L);
        let t = match (&self.public_ip, self.ip_busy) { (_, true) => "Looking up\u{2026}".to_string(), (Some(s), _) => s.clone(), _ => "Show public IP".to_string() };
        let tw = self.g.width(&t, META, 600);
        let hot = self.zone(IX + IW - tw - 6.0, y + 67.0, tw + 10.0, 22.0, Act::PublicIp);
        self.g.text(&t, IX + 120.0, y + 70.0, IW - 120.0, 16.0, META, 600, if hot { INK } else { self.link() }, Al::R);
    }

    fn disks(&mut self, y: f32, h: f32) {
        self.card(y, h);
        self.g.text("Drives", IX, y + 8.0, 80.0, 16.0, BODY, 600, INK, Al::L);
        for (l, c, r) in [("Read", self.blue, IW - 48.0), ("Write", TEAL, IW)] {
            let w = self.g.width(l, META, 400);
            self.g.text(l, IX + r - w - 2.0, y + 8.0, w + 2.0, 16.0, META, 400, self.ink2, Al::R);
            self.g.dot(IX + r - w - 7.0, y + 16.5, 3.0, c);
        }
        for i in 0..self.d.drives.len() {
            let d = &self.d.drives[i];
            let ry = y + 28.0 + i as f32 * 37.0;
            let free = d.free as f32 / d.total.max(1) as f32;
            let low = free < 0.15;
            let (l, f, r, w) = (d.letter, d.free, d.r, d.w);
            let max = d.rh.iter().chain(&d.wh).cloned().fold(1048576.0, f32::max);
            self.g.text(&format!("{l}:"), IX, ry, 20.0, 18.0, BODY, 600, INK, Al::L);
            self.g.text(&format!("{} free", bytes(f)), IX + 20.0, ry, 88.0, 18.0, META, 400, if low { AMBER } else { self.ink2 }, Al::L);
            self.g.fill(IX, ry + 21.0, 100.0, 5.0, 2.5, TRACK);
            self.g.fill(IX, ry + 21.0, 100.0 * (1.0 - free), 5.0, 2.5, if low { AMBER } else { 0xFF7F8FA3 });
            self.g.fill(IX + 112.0, ry + 27.0, 88.0, 1.0, 0.0, TRACK);
            self.spark(&self.d.drives[i].rh, IX + 112.0, ry + 27.0, 88.0, 24.0, max, self.blue, true);
            self.spark(&self.d.drives[i].wh, IX + 112.0, ry + 27.0, 88.0, 24.0, max, TEAL, true);
            for (j, (q, c)) in [(r, self.blue), (w, TEAL)].into_iter().enumerate() {
                let busy = q > 1024.0;
                self.g.text(&rate(q), IX + 206.0, ry - 1.0 + j as f32 * 15.0, IW - 206.0, 16.0, META, if busy { 600 } else { 400 }, if busy { INK } else { self.dim }, Al::R);
                if busy { self.g.dot(IX + 207.0, ry + 7.5 + j as f32 * 15.0, 2.0, c); }
            }
        }
    }

    // ---- settings ----
    fn settings_page(&mut self, h: f32) {
        let top = HEAD - self.page_scroll;
        let mut y = top;
        let c = self.cfg.clone();
        let mon = self.monitor_name();
        let inst = crate::sys::is_installed();
        self.card(y, 132.0);
        self.title("Position", y);
        self.seg(y + 30.0, &[("Pinned", Act::Mode(Mode::Pinned), c.mode == Mode::Pinned), ("On desktop", Act::Mode(Mode::Desktop), c.mode == Mode::Desktop), ("Window", Act::Mode(Mode::Window), c.mode == Mode::Window)], IX, IW);
        self.seg(y + 64.0, &[("Left edge", Act::Edge(false), !c.right), ("Right edge", Act::Edge(true), c.right)], IX, IW);
        self.pick("Screen", &mon, y + 97.0, Act::Monitor);
        y += 132.0 + GAP;
        let glass = c.look != Look::Solid;
        let ah = if glass { 102.0 } else { 68.0 };
        self.card(y, ah);
        self.title("Background", y);
        self.seg(y + 30.0, &[("Solid", Act::Look(Look::Solid), !glass), ("Frosted", Act::Look(Look::Frosted), c.look == Look::Frosted), ("Clear", Act::Look(Look::Clear), c.look == Look::Clear)], IX, IW);
        if glass { self.seg(y + 64.0, &[("Light tint", Act::Tint(0), c.tint == 0), ("Medium", Act::Tint(1), c.tint == 1), ("Dark", Act::Tint(2), c.tint == 2)], IX, IW); }
        y += ah + GAP;
        // Clock and text: typeface, colours and clock style.
        let th = 220.0;
        self.card(y, th);
        self.title("Clock and text", y);
        self.pick("Font", FONT_NAMES[c.font], y + 29.0, Act::Font);
        for (k, (label, cur)) in [("Time colour", c.clock_col), ("Date colour", c.date_col), ("Accent", c.accent)].into_iter().enumerate() {
            let ry = y + 62.0 + k as f32 * 30.0;
            self.g.text(label, IX, ry, 100.0, 26.0, BODY, 400, INK, Al::L);
            let colors: Vec<Argb> = if k == 2 { ACCENTS.iter().map(|a| a.1).collect() } else { COLORS.iter().map(|a| a.1).collect() };
            let n = colors.len();
            for (i, col) in colors.into_iter().enumerate() {
                let cx = IX + IW - 11.0 - (n - 1 - i) as f32 * 26.0;
                let act = match k { 0 => Act::ClockCol(i), 1 => Act::DateCol(i), _ => Act::Accent(i) };
                let hot = self.zone(cx - 12.0, ry, 24.0, 26.0, act);
                if i == cur { self.g.dot(cx, ry + 13.0, 11.0, 0xDDFFFFFF); self.g.dot(cx, ry + 13.0, 9.0, 0xFF0E1218); }
                else if hot { self.g.dot(cx, ry + 13.0, 10.5, 0x55FFFFFF); }
                self.g.dot(cx, ry + 13.0, 7.5, col);
            }
        }
        self.toggle("24-hour clock", c.h24, y + 154.0, Act::H24);
        self.toggle("Show seconds", c.secs, y + 184.0, Act::Secs);
        y += th + GAP;
        self.card(y, 156.0);
        self.title("Sections", y);
        for i in 0..7 {
            let (bx, by, bw) = (IX + (i % 2) as f32 * (IW / 2.0 + 3.0), y + 30.0 + (i / 2) as f32 * 30.0, IW / 2.0 - 3.0);
            let hot = self.zone(bx, by, bw, 26.0, Act::Section(i));
            let on = c.show[i];
            self.g.fill(bx, by, bw, 26.0, 6.0, if on { alpha(self.blue, 0.33) } else if hot { 0x22FFFFFF } else { 0x14FFFFFF });
            self.g.icon(if on { '\u{E73E}' } else { '\u{E710}' }, bx + 6.0, by, 16.0, 26.0, 11.0, if on { self.link() } else { self.ink2 });
            self.g.text(SECTIONS[i], bx + 28.0, by, bw - 30.0, 25.0, BODY, if on { 600 } else { 400 }, if on { INK } else { self.ink2 }, Al::L);
        }
        y += 156.0 + GAP;
        let ph = 466.0;
        self.card(y, ph);
        self.title("Prayer times", y);
        // Where: a city from the built-in world list, or the PC's own position from Windows.
        self.seg(y + 29.0, &[("Choose city", Act::Locate(false), !c.locate), ("Detect location", Act::Locate(true), c.locate)], IX, IW);
        let country = crate::places::country_name(&c.cc);
        if !c.locate {
            self.pick("Country", country, y + 62.0, Act::Country);
            self.pick("City", &c.place, y + 93.0, Act::City);
        } else {
            let (line, warn) = if self.loc_busy { ("Finding this PC's location\u{2026}".to_string(), false) }
                else if let Some(e) = &self.loc_err { (e.clone(), true) } else { (format!("{}, {}", c.place, country), false) };
            self.g.text(&line, IX, y + 62.0, IW, 28.0, BODY, if warn { 400 } else { 600 }, if warn { AMBER } else { INK }, Al::L);
            let coords = format!("{:.2}\u{B0} {}, {:.2}\u{B0} {}", c.lat.abs(), if c.lat >= 0.0 { "N" } else { "S" }, c.lon.abs(), if c.lon >= 0.0 { "E" } else { "W" });
            self.g.text(&coords, IX, y + 93.0, 160.0, 28.0, META, 400, self.ink2, Al::L);
            let (label, act) = if self.loc_err.is_some() { ("Windows settings", Act::LocSettings) } else { ("Update now", Act::Relocate) };
            let tw = self.g.width(label, META, 600);
            let hot = self.zone(IX + IW - tw - 6.0, y + 96.0, tw + 6.0, 22.0, act);
            self.g.text(label, IX + IW - tw - 6.0, y + 93.0, tw + 6.0, 28.0, META, 600, if hot { INK } else { self.link() }, Al::R);
        }
        let z = y + 64.0;
        self.pick("Madhab", prayer::SCHOOLS[c.school], z + 60.0, Act::School);
        self.pick("Method", prayer::METHODS[c.method].0, z + 91.0, Act::Method);
        let asr = if c.school == 0 { "Asr: shadow twice the object's height" } else { "Asr: shadow equal to the object's height" };
        self.g.text(asr, IX, z + 120.0, IW, 16.0, META, 400, self.ink2, Al::L);
        self.g.text("Hijri date", IX, z + 140.0, 90.0, 28.0, BODY, 400, INK, Al::L);
        let hj = prayer::hijri(self.date, c.hijri);
        self.g.text(&hj, IX + 90.0, z + 140.0, IW - 90.0 - 64.0, 28.0, META, 400, self.ink2, Al::R);
        for (s, a, o) in [('\u{E738}', -1, 56.0), ('\u{E710}', 1, 26.0)] {
            let hot = self.zone(IX + IW - o, z + 141.0, 26.0, 26.0, Act::Hijri(a));
            self.g.fill(IX + IW - o, z + 141.0, 26.0, 26.0, 6.0, if hot { 0x34FFFFFF } else { 0x1CFFFFFF });
            self.g.icon(s, IX + IW - o, z + 141.0, 26.0, 26.0, 10.0, INK);
        }
        // Fine-tuning, so the times can match a local mosque's timetable.
        self.g.fill(IX, z + 176.0, IW, 1.0, 0.0, TRACK);
        self.g.text("Adjust each time", IX, z + 182.0, 150.0, 18.0, BODY, 600, INK, Al::L);
        if c.adjust.iter().any(|&x| x != 0) {
            let hot = self.zone(IX + IW - 60.0, z + 180.0, 60.0, 22.0, Act::ResetAdjust);
            self.g.text("Reset", IX + IW - 60.0, z + 182.0, 60.0, 18.0, META, 600, if hot { INK } else { self.link() }, Al::R);
        } else { self.g.text("minutes", IX + IW - 80.0, z + 182.0, 80.0, 18.0, META, 400, self.ink2, Al::R); }
        for i in 0..6 {
            let ry = z + 206.0 + i as f32 * 28.0;
            let t = self.prayers[i];
            self.g.text(prayer::NAMES[i], IX, ry, 80.0, 26.0, BODY, 400, INK, Al::L);
            self.g.text(&self.hm_full(t), IX + 80.0, ry, 80.0, 26.0, META, 400, self.ink2, Al::L);
            let d = c.adjust[i];
            let v = if d == 0 { "0".to_string() } else if d > 0 { format!("+{d}") } else { format!("\u{2212}{}", -d) };
            self.g.text(&v, IX + IW - 60.0, ry, 34.0, 26.0, BODY, 600, if d == 0 { self.ink2 } else { INK }, Al::C);
            for (s, a, x) in [('\u{E738}', -1, IX + IW - 86.0), ('\u{E710}', 1, IX + IW - 26.0)] {
                let hot = self.zone(x, ry + 1.0, 26.0, 24.0, Act::Adjust(i, a));
                self.g.fill(x, ry + 1.0, 26.0, 24.0, 6.0, if hot { 0x34FFFFFF } else { 0x1CFFFFFF });
                self.g.icon(s, x, ry + 1.0, 26.0, 24.0, 10.0, INK);
            }
        }
        self.g.text("City list from GeoNames.org, CC BY 4.0", IX, z + 376.0, IW, 18.0, META, 400, self.dim, Al::L);
        y += ph + GAP;
        let nh = 226.0;
        self.card(y, nh);
        self.title("Notifications", y);
        self.toggle("5 minutes before and at azan", c.azan, y + 29.0, Act::Azan);
        let cw = (IW - 8.0) / 3.0;
        for i in 0..6 {
            let (bx, by) = (IX + (i % 3) as f32 * (cw + 4.0), y + 61.0 + (i / 3) as f32 * 30.0);
            let hot = self.zone(bx, by, cw, 26.0, Act::Alert(i));
            let on = c.alert[i];
            let live = on && c.azan;
            self.g.fill(bx, by, cw, 26.0, 6.0, if live { alpha(self.blue, 0.33) } else if on { alpha(self.blue, 0.16) } else if hot { 0x22FFFFFF } else { 0x14FFFFFF });
            self.g.icon(if on { '\u{E73E}' } else { '\u{E710}' }, bx + 4.0, by, 16.0, 26.0, 10.0, if live { self.link() } else { self.ink2 });
            self.g.text(prayer::NAMES[i], bx + 22.0, by, cw - 24.0, 25.0, BODY, if on { 600 } else { 400 }, if live { INK } else { self.ink2 }, Al::L);
        }
        self.toggle("Play a sound", c.sound, y + 123.0, Act::Sound);
        self.toggle("When a drive has under 10% free", c.low, y + 153.0, Act::Low);
        self.button("Show a test notification", IX, y + 189.0, IW, Act::TestNote, 0x1CFFFFFF);
        y += nh + GAP;
        let ih = if inst { 134.0 } else { 154.0 };
        self.card(y, ih);
        self.title("App", y);
        if inst {
            self.toggle("Start when I sign in to Windows", self.auto, y + 29.0, Act::Auto);
            if crate::sys::packaged() { self.button("Quit", IX, y + 62.0, IW, Act::Quit, 0x1CFFFFFF); }
            else {
                self.button("Uninstall", IX, y + 62.0, IW / 2.0 - 3.0, Act::Uninstall, 0x1CFFFFFF);
                self.button("Quit", IX + IW / 2.0 + 3.0, y + 62.0, IW / 2.0 - 3.0, Act::Quit, 0x1CFFFFFF);
            }
        } else {
            self.g.text("Installs for you only and starts when you sign in.", IX, y + 26.0, IW, 18.0, META, 400, self.ink2, Al::L);
            self.button("Install on this PC", IX, y + 49.0, IW, Act::Install, 0xFF2868B0);
            self.button("Quit", IX, y + 82.0, IW, Act::Quit, 0x1CFFFFFF);
        }
        self.button("Reset settings", IX, y + ih - 38.0, IW, Act::ResetSettings, 0x1CFFFFFF);
        y += ih + GAP;
        // Contributors: one tag per GitHub account, laid out in rows, each opening that profile.
        let names = contributors();
        let mut tags = Vec::new();
        let (mut tx, mut ty) = (IX, 0.0f32);
        for (i, n) in names.iter().enumerate() {
            let tw = (self.g.width(n, META, 600) + 22.0).min(IW);
            if tx > IX && tx + tw > IX + IW { tx = IX; ty += 28.0; }
            tags.push((i, tx, ty, tw));
            tx += tw + 6.0;
        }
        let rows = if names.is_empty() { 0.0 } else { ty + 24.0 };
        let kh = 122.0 + rows + 34.0;
        self.card(y, kh);
        self.title("About", y);
        self.g.text("\u{A9} 2026 M Saqib Zafar", IX, y + 29.0, IW, 18.0, META, 400, self.ink2, Al::L);
        self.g.text("Released under the MIT License.", IX, y + 45.0, IW, 18.0, META, 400, self.ink2, Al::L);
        let src = "Source code on GitHub";
        let sw = self.g.width(src, META, 600) + 4.0;
        let hot = self.zone(IX, y + 67.0, sw, 20.0, Act::Repo);
        self.g.text(src, IX, y + 65.0, sw, 22.0, META, 600, if hot { INK } else { self.link() }, Al::L);
        self.g.fill(IX, y + 92.0, IW, 1.0, 0.0, TRACK);
        self.g.text("Contributors", IX, y + 98.0, IW, 18.0, BODY, 600, INK, Al::L);
        for (i, bx, by, bw) in tags {
            let by = y + 122.0 + by;
            let hot = self.zone(bx, by, bw, 24.0, Act::Profile(i));
            self.g.fill(bx, by, bw, 24.0, 12.0, if hot { alpha(self.blue, 0.33) } else { alpha(self.blue, 0.16) });
            self.g.text(&names[i], bx, by, bw, 23.0, META, 600, if hot { INK } else { self.link() }, Al::C);
        }
        self.g.text(concat!("Sidebar Dock ", env!("CARGO_PKG_VERSION")), IX, y + kh - 26.0, IW, 18.0, META, 400, self.dim, Al::C);
        y += kh + GAP + 2.0;
        self.page_max = (y - top - (h - HEAD)).max(0.0);
        self.page_scroll = self.page_scroll.min(self.page_max);
    }
    /// The notification card. `shown` 0..1 is how far it has slid up; `left` 0..1 is the time bar.
    pub fn paint_toast(&mut self, n: &Note, h: f32, shown: f32, left: f32) {
        let ch = h - GAP;
        let y = GAP * 0.5 + (1.0 - shown) * h;
        self.g.shadow = false;
        self.g.fill(X, y, W, ch, 12.0, 0xFA171C24);
        self.g.grad(X, y, W, ch, 12.0, alpha(n.accent, 0.16), 0x00000000, true);
        self.g.stroke(X, y, W, ch, 12.0, 0x2EFFFFFF, 1.0);
        self.g.dot(IX + 19.0, y + ch / 2.0, 19.0, alpha(n.accent, 0.22));
        self.g.icon(n.icon, IX, y + ch / 2.0 - 19.0, 38.0, 38.0, 17.0, n.accent);
        let tx = IX + 50.0;
        self.g.text(&n.title, tx, y + 15.0, IW - 70.0, 22.0, 15.5, 600, INK, Al::L);
        self.g.text(&n.body, tx, y + 38.0, IW - 52.0, 18.0, META, 400, 0xFFC6D0DB, Al::L);
        self.g.icon('\u{E711}', X + W - 30.0, y + 8.0, 22.0, 22.0, 9.0, 0xFF9DA9B7);
        if left > 0.0 { self.g.fill(tx, y + ch - 11.0, (IW - 52.0) * left, 2.0, 1.0, alpha(n.accent, 0.8)); }
    }
    fn title(&mut self, s: &str, y: f32) { self.g.text(s, IX, y + 8.0, IW, 18.0, BODY, 600, INK, Al::L); }
    fn button(&mut self, s: &str, x: f32, y: f32, w: f32, a: Act, c: Argb) {
        let hot = self.zone(x, y, w, 28.0, a);
        self.g.fill(x, y, w, 28.0, 6.0, if hot { mix(c, !0, 0.12) } else { c });
        self.g.text(s, x, y, w, 27.0, BODY, 600, INK, Al::C);
    }
    fn seg(&mut self, y: f32, o: &[(&str, Act, bool)], x: f32, w: f32) {
        self.g.fill(x, y, w, 28.0, 7.0, 0x50000000);
        let bw = (w - 4.0) / o.len() as f32;
        for (i, (l, a, on)) in o.iter().enumerate() {
            let bx = x + 2.0 + i as f32 * bw;
            let hot = self.zone(bx, y, bw, 28.0, a.clone());
            if *on { self.g.fill(bx, y + 2.0, bw, 24.0, 5.0, 0x2BFFFFFF); }
            self.g.text(l, bx, y, bw, 27.0, BODY, if *on { 600 } else { 400 }, if *on || hot { INK } else { self.ink2 }, Al::C);
        }
    }
    fn pick(&mut self, l: &str, val: &str, y: f32, a: Act) {
        let hot = self.zone(IX + 90.0, y, IW - 90.0, 28.0, a);
        self.g.text(l, IX, y, 90.0, 28.0, BODY, 400, INK, Al::L);
        self.g.text(val, IX + 90.0, y, IW - 90.0 - 18.0, 28.0, BODY, 600, if hot { INK } else { self.link() }, Al::R);
        self.g.icon('\u{E70D}', IX + IW - 14.0, y + 1.0, 14.0, 28.0, 9.0, self.ink2);
    }
    fn toggle(&mut self, l: &str, on: bool, y: f32, a: Act) {
        self.zone(IX, y, IW, 28.0, a);
        self.g.text(l, IX, y, IW - 44.0, 28.0, BODY, 400, INK, Al::L);
        let x = IX + IW - 36.0;
        if on { self.g.fill(x, y + 5.0, 36.0, 18.0, 9.0, self.blue); self.g.dot(x + 27.0, y + 14.0, 6.0, 0xFF08121F); }
        else { self.g.stroke(x, y + 5.0, 36.0, 18.0, 9.0, 0xFF7C8896, 1.0); self.g.dot(x + 9.0, y + 14.0, 5.0, 0xFFB8C2CD); }
    }
}

/// GitHub accounts that have contributed to the project, from assets/contributors.txt.
/// The release workflow refreshes that file from GitHub's public contributors list, so the
/// app itself never goes online for it. Only valid GitHub user names are kept.
pub fn contributors() -> Vec<&'static str> {
    include_str!("../assets/contributors.txt").lines().map(str::trim)
        .filter(|n| !n.is_empty() && n.len() <= 39 && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn contributors_are_listed() {
        let c = super::contributors();
        assert!(c.contains(&"SaqibZafar"));
        assert!(c.iter().all(|n| !n.contains('/')));
    }
}
