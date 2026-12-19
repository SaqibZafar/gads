//! Two small pop-up windows the dock borrows when a drop-down menu is not enough: a list you can search,
//! and a box to type text in. Both block until the user finishes and return what was chosen or typed.
//!
//! They are ordinary (not layered) windows, because a layered window cannot hold the Windows text box that typing
//! needs. Everything except that text box is drawn with the dock's own drawing layer and copied in on WM_PAINT.
//! Each runs its own message loop, like a menu does, so the dock keeps redrawing underneath.
use crate::gfx::{alpha, mix, Al, Argb, Gfx};
use crate::i18n::t;
use crate::ui::{Theme, BODY, META};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// One row of a searchable list: the text, a smaller line under it (may be empty), and whether it is the current choice.
#[derive(Clone, Default)]
pub struct Choice { pub label: String, pub hint: String, pub on: bool }

/// What `pick_with` can add to a plain list.
#[derive(Default)]
pub struct Extra<'a> {
    /// Section headings: the index of the first item under each heading, and the heading.
    pub heads: &'a [(usize, String)],
    /// For a list of typefaces: per item, the family to show `sample` in ("" for none). May be shorter than the items.
    pub faces: &'a [String],
    /// The words shown in each item's own typeface.
    pub sample: &'a str,
    /// Grey text in the empty search box; "Search" when empty.
    pub search: &'a str,
}

/// The longest text `prompt` accepts, in characters.
pub const MAX_TEXT: usize = 4000;

/// Colours for the pop-ups, taken from the dock's theme by `set_style`.
#[derive(Clone)]
struct Look {
    card: Argb, edge: Argb, field: Argb, field_edge: Argb, ink: Argb, ink2: Argb, dim: Argb, accent: Argb, on_accent: Argb,
    hc: bool, round: bool, family: String,
}
impl Look {
    /// The dark theme, used until the dock calls `set_style`.
    fn dark() -> Look {
        Look { card: 0xFF1B2129, edge: 0xFF3A4450, field: 0xFF12171D, field_edge: 0xFF333C47, ink: 0xFFF3F6F9, ink2: 0xFFA9B4C1, dim: 0xFF8D99A8,
            accent: 0xFF4F9EF5, on_accent: 0xFF08121F, hc: false, round: true, family: "Geist".into() }
    }
    fn from(th: &Theme, family: &str) -> Look {
        let family = family.to_string();
        if th.hc {
            return Look { card: 0xFF000000, edge: !0, field: 0xFF000000, field_edge: !0, ink: !0, ink2: !0, dim: !0, accent: th.accent, on_accent: th.on_accent, hc: true, round: false, family };
        }
        if th.light {
            return Look { card: 0xFFFFFFFF, edge: 0xFFCDD4DC, field: 0xFFF2F4F7, field_edge: 0xFFD6DCE3, ink: th.ink, ink2: th.ink2, dim: th.dim, accent: th.accent, on_accent: th.on_accent, hc: false, round: !th.flat, family };
        }
        Look { ink: th.ink, ink2: th.ink2, dim: th.dim, accent: th.accent, on_accent: th.on_accent, round: !th.flat, family, ..Look::dark() }
    }
    /// The highlight behind the row under the pointer or the keyboard.
    fn row(&self) -> Argb { if self.hc { 0xFF3A3A3A } else { mix(self.card, self.ink, 0.09) } }
}
static STYLE: Mutex<Option<Look>> = Mutex::new(None);

/// Tells the pop-ups how the dock looks: its theme and typeface. Until this is called they use the dark theme and Geist.
/// The reading direction always follows the current language (`i18n::rtl()`, which the dock mirrors itself by), so
/// `rtl` is not kept: a style set before the user switched from Urdu to English must not leave the pop-ups mirrored.
pub fn set_style(th: &Theme, family: &str, rtl: bool) {
    let _ = rtl;
    if let Ok(mut s) = STYLE.lock() { *s = Some(Look::from(th, family)); }
}
fn look() -> Look { STYLE.lock().ok().and_then(|s| s.clone()).unwrap_or_else(Look::dark) }

/// Shows a searchable list titled `title` near the pointer and returns the index of the chosen row.
pub fn pick(owner: HWND, title: &str, items: &[Choice]) -> Option<usize> { pick_with(owner, title, items, &Extra::default()) }

/// `pick` with section headings and, for typefaces, a sample of each.
pub fn pick_with(owner: HWND, title: &str, items: &[Choice], x: &Extra) -> Option<usize> {
    if items.is_empty() { return None; }
    let keys = items.iter().map(|c| (c.label.to_lowercase(), c.hint.to_lowercase())).collect();
    let list = List { items: items.to_vec(), keys, heads: x.heads.to_vec(), faces: x.faces.to_vec(), sample: x.sample.to_string(), rows: vec![], tops: vec![], scroll: 0.0, sel: None, empty: true };
    let search = if x.search.is_empty() { t("Search").to_string() } else { x.search.to_string() };
    match run(owner, Kind::Pick(list), title, &search, "") { Done::Pick(i) => Some(i), _ => None }
}
/// Asks for a line of text (or several lines when `multiline`), starting from `text`. None when cancelled.
pub fn prompt(owner: HWND, title: &str, text: &str, multiline: bool) -> Option<String> {
    match run(owner, Kind::Prompt { multiline, hot: 0, lines: (0, 0, 1), drag: None }, title, "", text) { Done::Text(s) => Some(s), _ => None }
}

// ---- what is pure arithmetic, kept apart so it can be tested ----

/// A visible line of the list: a heading (its index in `heads`) or an item (its index in the caller's items).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Row { Head(usize), Item(usize) }
const HEAD_H: f32 = 28.0;
fn item_h(c: &Choice) -> f32 { if c.hint.is_empty() { 32.0 } else { 44.0 } }

/// The rows that match `query` (case-insensitive, in the label or the hint), with each heading kept only when
/// something under it matches.
fn filter(keys: &[(String, String)], heads: &[(usize, String)], query: &str) -> Vec<Row> {
    let q = query.trim().to_lowercase();
    let mut out = vec![];
    let mut head: Option<usize> = None;
    let mut hi = 0;
    for (i, (l, h)) in keys.iter().enumerate() {
        while hi < heads.len() && heads[hi].0 <= i { head = Some(hi); hi += 1; }
        if !q.is_empty() && !l.contains(&q) && !h.contains(&q) { continue; }
        if let Some(k) = head.take() { out.push(Row::Head(k)); }
        out.push(Row::Item(i));
    }
    out
}
/// The next item row from `from` in direction `step` (+1 or -1, or a page as ±n), skipping headings.
fn step(rows: &[Row], from: Option<usize>, step: i32) -> Option<usize> {
    let items: Vec<usize> = rows.iter().enumerate().filter(|r| matches!(r.1, Row::Item(_))).map(|r| r.0).collect();
    if items.is_empty() { return None; }
    let at = from.and_then(|f| items.iter().position(|&r| r == f));
    let k = match at { None => if step >= 0 { 0 } else { items.len() - 1 }, Some(p) => (p as i64 + step as i64).clamp(0, items.len() as i64 - 1) as usize };
    Some(items[k])
}
/// Where a pop-up of size (w, h) goes for a pointer at (x, y): beside the pointer (to its left when reading right to
/// left), below it unless there is no room, and always inside the work area `wa` with a small margin.
fn place(x: i32, y: i32, w: i32, h: i32, wa: RECT, rtl: bool, m: i32) -> (i32, i32) {
    let mut px = if rtl { x - w + m * 2 } else { x - m * 2 };
    let mut py = y + m;
    if py + h > wa.bottom - m { py = y - h - m; }
    px = px.min(wa.right - w - m).max(wa.left + m);
    py = py.min(wa.bottom - h - m).max(wa.top + m);
    (px, py)
}
/// Text as the Windows text box wants it: at most `MAX_TEXT` characters, and "\r\n" line ends when it has several lines.
fn to_box(s: &str, multiline: bool) -> String {
    let s: String = s.chars().take(MAX_TEXT).collect();
    let s = s.replace("\r\n", "\n");
    if multiline { s.replace('\n', "\r\n") } else { s.replace('\n', " ") }
}
fn from_box(s: &str) -> String { s.replace("\r\n", "\n").chars().take(MAX_TEXT).collect() }

// ---- the window ----

struct List {
    items: Vec<Choice>, keys: Vec<(String, String)>, heads: Vec<(usize, String)>, faces: Vec<String>, sample: String,
    rows: Vec<Row>, tops: Vec<f32>, scroll: f32, sel: Option<usize>, empty: bool,
}
enum Kind {
    Pick(List),
    /// `hot`: 1 OK, 2 Cancel under the pointer. `lines`: first visible line, lines in view, all lines.
    /// `drag`: where the scroll thumb was grabbed (pointer y, first line then).
    Prompt { multiline: bool, hot: u8, lines: (i32, i32, i32), drag: Option<(f32, i32)> },
}
enum Done { No, Cancel, Pick(usize), Text(String) }

struct Pop {
    kind: Kind, hwnd: HWND, edit: HWND, g: Gfx, lk: Look, rtl: bool, s: f32, w: f32, h: f32,
    title: String, search: String, font: HFONT, brush: HBRUSH, done: Done,
    /// The window that had the keyboard before, given back when the pop-up closes; and whether ours ever had it.
    before: HWND, had: bool, line_h: f32, fonts: Vec<HSTRING>,
    /// For a pop-up that never got the keyboard: the foreground window once things settle, and timer ticks so far.
    watch: HWND, ticks: u32,
}
const PICK_W: f32 = 300.0;
const PROMPT_W: f32 = 340.0;
const LIST_MAX: f32 = 420.0;
const MULTI_H: f32 = 150.0;
const EM_SETLIMIT: u32 = 0x00C5;
const EM_GETFIRSTVISIBLELINE: u32 = 0x00CE;
const EM_GETLINECOUNT: u32 = 0x00BA;
const EM_LINESCROLL: u32 = 0x00B6;
const EM_SETSEL: u32 = 0x00B1;
const EM_GETSEL: u32 = 0x00B0;
const EM_SCROLLCARET: u32 = 0x00B7;
const EN_VSCROLL: u32 = 0x0602;

impl Pop {
    fn title_h(&self) -> f32 { if self.title.is_empty() { 8.0 } else { 38.0 } }
    /// The search box (pick) or the text box's frame (prompt), in dock units.
    fn field(&self) -> (f32, f32, f32, f32) {
        match &self.kind {
            Kind::Pick(_) => (8.0, self.title_h(), self.w - 16.0, 34.0),
            Kind::Prompt { multiline, .. } => (12.0, self.title_h(), self.w - 24.0, if *multiline { MULTI_H } else { 36.0 }),
        }
    }
    fn list_top(&self) -> f32 { let f = self.field(); f.1 + f.3 + 6.0 }
    fn list_h(&self) -> f32 { self.h - 6.0 - self.list_top() }
    fn buttons(&self) -> (f32, f32, f32) { let f = self.field(); (self.w - 12.0 - 84.0, self.w - 12.0 - 84.0 - 8.0 - 84.0, f.1 + f.3 + 12.0) }
    /// A pointer position in window pixels, in dock units read left to right.
    fn unit(&self, lp: LPARAM) -> (f32, f32) {
        let (x, y) = ((lp.0 & 0xFFFF) as i16 as f32 / self.s, (lp.0 >> 16 & 0xFFFF) as i16 as f32 / self.s);
        (if self.rtl { self.w - x } else { x }, y)
    }
    /// The text box's place in pixels. An empty search box shrinks to its caret, so the grey hint drawn behind it shows.
    fn edit_rect(&self) -> (i32, i32, i32, i32) {
        let (fx, fy, fw, fh) = self.field();
        let px = |v: f32| (v * self.s).round() as i32;
        let lh = self.line_h;
        let (x, w, y, h) = match &self.kind {
            Kind::Pick(l) => { let (x, w) = (fx + 32.0, fw - 32.0 - 10.0); (x, if l.empty { 3.0 } else { w }, fy + (fh - lh) / 2.0, lh) }
            Kind::Prompt { multiline: true, .. } => (fx + 10.0, fw - 10.0 - 16.0, fy + 8.0, ((fh - 16.0) / lh).floor().max(1.0) * lh),
            Kind::Prompt { .. } => (fx + 10.0, fw - 20.0, fy + (fh - lh) / 2.0, lh),
        };
        // Read right to left, the box sits at the mirrored place, so an empty search box keeps to the side text starts on.
        let x = if self.rtl { self.w - x - w } else { x };
        (px(x), px(y), px(w).max(2), px(h).max(2))
    }

    fn refilter(&mut self) {
        let q = text_of(self.edit);
        let Kind::Pick(l) = &mut self.kind else { return };
        let was = l.empty;
        l.empty = q.is_empty();
        l.rows = filter(&l.keys, &l.heads, &q);
        l.tops = tops(&l.rows, &l.items);
        l.scroll = 0.0;
        l.sel = step(&l.rows, None, 1);
        if q.is_empty() { if let Some(i) = l.rows.iter().position(|r| matches!(r, Row::Item(k) if l.items[*k].on)) { l.sel = Some(i); } }
        if was != l.empty {
            let (x, y, w, h) = self.edit_rect();
            unsafe {
                let _ = MoveWindow(self.edit, x, y, w, h, true);
                // While it was one caret wide the box scrolled its first letter out of view; bring the start back.
                let caret = SendMessageW(self.edit, EM_GETSEL, None, None).0 as usize >> 16 & 0xFFFF;
                SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(0)));
                SendMessageW(self.edit, EM_SCROLLCARET, None, None);
                SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(caret)), Some(LPARAM(caret as isize)));
            }
        }
        self.show_sel(true);
        self.redraw();
    }
    /// Scrolls so the selected row is in view; `centre` puts it in the middle (for the current choice on opening).
    fn show_sel(&mut self, centre: bool) {
        let view = self.list_h();
        let Kind::Pick(l) = &mut self.kind else { return };
        let Some(i) = l.sel else { return };
        let (top, h) = (l.tops[i], l.tops[i + 1] - l.tops[i]);
        // Keep the heading above the first item of a section in view too.
        let top = if i > 0 && matches!(l.rows[i - 1], Row::Head(_)) { l.tops[i - 1] } else { top };
        if centre { l.scroll = top - (view - h) / 2.0; }
        else if top < l.scroll { l.scroll = top; }
        else if l.tops[i + 1] > l.scroll + view { l.scroll = l.tops[i + 1] - view; }
        let max = (l.tops.last().copied().unwrap_or(0.0) - view).max(0.0);
        l.scroll = l.scroll.clamp(0.0, max);
    }
    fn scroll_by(&mut self, dy: f32) {
        let view = self.list_h();
        if let Kind::Pick(l) = &mut self.kind {
            let max = (l.tops.last().copied().unwrap_or(0.0) - view).max(0.0);
            l.scroll = (l.scroll + dy).clamp(0.0, max);
        }
        self.redraw();
    }
    fn row_at(&self, y: f32) -> Option<usize> {
        let Kind::Pick(l) = &self.kind else { return None };
        let top = self.list_top();
        if y < top || y >= top + self.list_h() { return None; }
        let y = y - top + l.scroll;
        let i = l.tops.partition_point(|&t| t <= y).checked_sub(1)?;
        matches!(l.rows.get(i), Some(Row::Item(_))).then_some(i)
    }
    fn redraw(&self) { unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); } }

    fn paint(&mut self, pw: i32, ph: i32) {
        if self.g.begin(pw, ph, self.s).is_err() { return; }
        self.g.set_rtl(self.rtl, self.w);
        let lk = self.lk.clone();
        let (w, h) = (self.w, self.h);
        self.g.fill(0.0, 0.0, w, h, 0.0, lk.card);
        self.g.stroke(0.0, 0.0, w, h, 0.0, lk.edge, 1.0);
        if !self.title.is_empty() { let s = self.title.clone(); self.g.text(&s, 14.0, 8.0, w - 28.0, 24.0, BODY, 600, lk.ink, Al::L); }
        let (fx, fy, fw, fh) = self.field();
        let r = if lk.round { 7.0 } else { 0.0 };
        self.g.fill(fx, fy, fw, fh, r, lk.field);
        self.g.stroke(fx, fy, fw, fh, r, lk.field_edge, 1.0);
        match &self.kind {
            Kind::Pick(_) => self.paint_list(),
            Kind::Prompt { .. } => self.paint_prompt(),
        }
        self.g.end();
    }
    fn paint_list(&mut self) {
        let lk = self.lk.clone();
        let (fx, fy, _, fh) = self.field();
        let (w, top, view) = (self.w, self.list_top(), self.list_h());
        self.g.icon('\u{E721}', fx + 8.0, fy, 18.0, fh, 13.0, lk.dim);
        let Kind::Pick(l) = &self.kind else { return };
        if l.empty { let s = self.search.clone(); self.g.text(&s, fx + 36.0, fy, w - 2.0 * fx - 46.0, fh, BODY, 400, lk.dim, Al::L); }
        let Kind::Pick(l) = &self.kind else { return };
        let (scroll, sel, total) = (l.scroll, l.sel, l.tops.last().copied().unwrap_or(0.0));
        if l.rows.is_empty() { let s = t("Nothing matches"); self.g.text(s, 14.0, top + 10.0, w - 28.0, 28.0, BODY, 400, lk.dim, Al::C); return; }
        // Only the rows in view are drawn, so a list of two thousand typefaces costs no more than one of ten.
        let first = l.tops.partition_point(|&t| t <= scroll).saturating_sub(1);
        let mut shown = vec![];
        for i in first..l.rows.len() {
            let y = top + l.tops[i] - scroll;
            if y >= top + view { break; }
            shown.push((i, y, l.tops[i + 1] - l.tops[i], l.rows[i]));
        }
        let home = self.lk.family.clone();
        self.g.clip(0.0, top, w, view);
        for (i, y, rh, row) in shown {
            let Kind::Pick(l) = &self.kind else { break };
            match row {
                Row::Head(k) => {
                    let s = l.heads.get(k).map(|h| h.1.to_uppercase()).unwrap_or_default();
                    self.g.text(&s, 14.0, y + 10.0, w - 28.0, rh - 12.0, 10.5, 600, lk.dim, Al::L);
                }
                Row::Item(k) => {
                    let Some(c) = l.items.get(k).cloned() else { continue };
                    let face = l.faces.get(k).cloned().unwrap_or_default();
                    let sample = l.sample.clone();
                    if sel == Some(i) {
                        self.g.fill(6.0, y + 1.0, w - 12.0, rh - 2.0, if lk.round { 6.0 } else { 0.0 }, lk.row());
                        if lk.hc { self.g.stroke(6.0, y + 1.0, w - 12.0, rh - 2.0, 0.0, lk.accent, 1.0); }
                    }
                    let mut right = 14.0;
                    if c.on { self.g.icon('\u{E73E}', w - 14.0 - 16.0, y, 16.0, rh, 12.0, lk.accent); right += 22.0; }
                    let mut lw = w - 14.0 - right;
                    let wt = if c.on { 600 } else { 400 };
                    if !face.is_empty() && !sample.is_empty() {
                        // The sample gets what the name and hint leave free, so they are not cut for it.
                        let need = self.g.width(&c.label, BODY, wt).max(self.g.width(&c.hint, META, 400));
                        self.g.set_family(&face);
                        let sw = self.g.width(&sample, 15.0, 400);
                        // A sample that would be cut is left out rather than shown half.
                        if sw <= lw - need - 12.0 {
                            self.g.text(&sample, w - right - sw, y, sw, rh, 15.0, 400, lk.ink, Al::R);
                            lw -= sw + 8.0;
                        }
                        self.g.set_family(&home);
                    }
                    if c.hint.is_empty() { self.g.text(&c.label, 14.0, y, lw, rh, BODY, wt, lk.ink, Al::L); }
                    else {
                        self.g.text(&c.label, 14.0, y + 5.0, lw, 18.0, BODY, wt, lk.ink, Al::L);
                        self.g.text(&c.hint, 14.0, y + 23.0, lw, 15.0, META, 400, lk.ink2, Al::L);
                    }
                }
            }
        }
        self.g.unclip();
        if total > view {
            let th = (view * view / total).max(24.0);
            let ty = top + (view - th) * (scroll / (total - view));
            self.g.fill(w - 5.0, ty, 3.0, th, 1.5, alpha(lk.ink, 0.28));
        }
    }
    fn paint_prompt(&mut self) {
        let lk = self.lk.clone();
        let (fx, fy, fw, fh) = self.field();
        let Kind::Prompt { multiline, hot, lines, drag } = self.kind else { return };
        if multiline && lines.2 > lines.1 {
            // Our own thin scroll bar: the text box's classic one would be grey on the dark card.
            let (tx, ty, th) = (fx + fw - 9.0, fy + 6.0, fh - 12.0);
            let k = (lines.1 as f32 / lines.2 as f32).clamp(0.1, 1.0);
            let span = (lines.2 - lines.1).max(1) as f32;
            let thumb = (th * k).max(20.0);
            let y = ty + (th - thumb) * (lines.0 as f32 / span).clamp(0.0, 1.0);
            self.g.fill(tx, y, 4.0, thumb, 2.0, alpha(lk.ink, if drag.is_some() { 0.5 } else { 0.3 }));
        }
        let (ok, cancel, by) = self.buttons();
        if multiline { self.g.text(t("Ctrl+Enter to finish"), 14.0, by, cancel - 22.0, 30.0, META, 400, lk.dim, Al::L); }
        let r = if lk.round { 7.0 } else { 0.0 };
        self.g.fill(cancel, by, 84.0, 30.0, r, if hot == 2 { lk.row() } else { mix(lk.card, lk.ink, 0.05) });
        self.g.stroke(cancel, by, 84.0, 30.0, r, lk.field_edge, 1.0);
        self.g.text(t("Cancel"), cancel, by, 84.0, 30.0, BODY, 600, lk.ink, Al::C);
        self.g.fill(ok, by, 84.0, 30.0, r, if hot == 1 { mix(lk.accent, lk.ink, 0.15) } else { lk.accent });
        self.g.text(t("OK"), ok, by, 84.0, 30.0, BODY, 600, lk.on_accent, Al::C);
    }
    /// Keeps our scroll bar in step with the text box after anything that may have moved it.
    fn sync_lines(&mut self) {
        let edit = self.edit;
        if let Kind::Prompt { multiline: true, lines, .. } = &mut self.kind {
            let now = unsafe { (SendMessageW(edit, EM_GETFIRSTVISIBLELINE, None, None).0 as i32, lines.1, SendMessageW(edit, EM_GETLINECOUNT, None, None).0 as i32) };
            if now != *lines { *lines = now; self.redraw(); }
        }
    }
    fn finish(&mut self, ok: bool) {
        self.done = match (&self.kind, ok) {
            (_, false) => Done::Cancel,
            (Kind::Pick(l), true) => match l.sel.and_then(|i| l.rows.get(i)) { Some(Row::Item(k)) => Done::Pick(*k), _ => return },
            (Kind::Prompt { .. }, true) => Done::Text(from_box(&text_of(self.edit))),
        };
    }
}
/// Where each row starts, with one more entry for where the last one ends.
fn tops(rows: &[Row], items: &[Choice]) -> Vec<f32> {
    let mut y = 0.0;
    let mut out = Vec::with_capacity(rows.len() + 1);
    for r in rows {
        out.push(y);
        y += match r { Row::Head(_) => HEAD_H, Row::Item(k) => items.get(*k).map_or(32.0, item_h) };
    }
    out.push(y);
    out
}
fn text_of(h: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(h).clamp(0, MAX_TEXT as i32 * 2 + 16) as usize;
        let mut b = vec![0u16; n + 1];
        let got = GetWindowTextW(h, &mut b).max(0) as usize;
        String::from_utf16_lossy(&b[..got.min(n)])
    }
}
fn colorref(c: Argb) -> COLORREF { COLORREF((c >> 16 & 255) | (c & 0xFF00) | (c & 255) << 16) }

fn scale_at(p: POINT) -> (f32, RECT) {
    unsafe {
        let m = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut i);
        ((x as f32 / 96.0).clamp(0.5, 5.0), i.rcWork)
    }
}

/// When the last pop-up closed and the window it handed the keyboard back to.
static LAST: Mutex<Option<(std::time::Instant, isize)>> = Mutex::new(None);

fn run(owner: HWND, kind: Kind, title: &str, search: &str, text: &str) -> Done {
    // One pop-up straight after another: let the hand-back of the keyboard finish first, or it would arrive after the
    // new pop-up took the keyboard and close it at once.
    if let Some((at, h)) = LAST.lock().ok().and_then(|l| *l) {
        while at.elapsed().as_millis() < 400 && unsafe { GetForegroundWindow() }.0 as isize != h { std::thread::sleep(std::time::Duration::from_millis(10)); }
    }
    let lk = look();
    let rtl = crate::i18n::rtl();
    let Ok(mut g) = Gfx::new() else { return Done::Cancel };
    g.set_family(&lk.family);
    let needs_own = lk.family != "Geist" || matches!(&kind, Kind::Pick(l) if l.faces.iter().any(|f| !f.is_empty()));
    if needs_own { let _ = g.load_fonts(&crate::sys::font_files()); }
    unsafe {
        let inst = GetModuleHandleW(None).unwrap_or_default();
        let wc = WNDCLASSW { style: CS_DROPSHADOW, lpfnWndProc: Some(wndproc), hInstance: inst.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: w!("SidebarDockPopup"), ..Default::default() };
        RegisterClassW(&wc); // fails harmlessly when already registered
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let (s, wa) = scale_at(pt);
        // Lets the tests draw at another scaling than this PC's monitor has.
        #[cfg(test)]
        let s = std::env::var("PICKER_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(s);
        let multiline = matches!(kind, Kind::Prompt { multiline: true, .. });
        let w = match kind { Kind::Pick(_) => PICK_W, _ => PROMPT_W };
        let mut p = Box::new(Pop { kind, hwnd: HWND::default(), edit: HWND::default(), g, lk: lk.clone(), rtl, s, w, h: 100.0, title: title.to_string(), search: search.to_string(),
            font: HFONT::default(), brush: CreateSolidBrush(colorref(lk.field)), done: Done::No, before: GetForegroundWindow(), had: false, line_h: 18.0, fonts: vec![], watch: HWND::default(), ticks: 0 });
        // Height: the whole list up to a limit (it never changes while typing, so the window doesn't jump), or the prompt.
        let (room, title_h) = ((wa.bottom - wa.top) as f32 / s - 16.0, p.title_h());
        p.h = match &mut p.kind {
            Kind::Pick(l) => {
                l.rows = filter(&l.keys, &l.heads, "");
                l.tops = tops(&l.rows, &l.items);
                let content = l.tops.last().copied().unwrap_or(0.0).clamp(64.0, LIST_MAX);
                (title_h + 34.0 + 6.0 + content + 6.0).min(room)
            }
            Kind::Prompt { .. } => { let f = p.field(); f.1 + f.3 + 12.0 + 30.0 + 12.0 }
        };
        let (pw, ph) = ((p.w * s).round() as i32, (p.h * s).round() as i32);
        let (x, y) = place(pt.x, pt.y, pw, ph, wa, rtl, (8.0 * s) as i32);
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("SidebarDockPopup"), &HSTRING::from(title), WS_POPUP | WS_CLIPCHILDREN, x, y, pw, ph, (!owner.is_invalid()).then_some(owner), None, Some(inst.into()), None) else {
            let _ = DeleteObject(p.brush.into());
            return Done::Cancel;
        };
        p.hwnd = hwnd;
        let corner = if lk.round { DWMWCP_ROUND } else { DWMWCP_DONOTROUND };
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as _, 4);
        let edge = colorref(lk.edge);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &edge as *const _ as _, 4);

        // The text box uses a Windows font: GDI cannot reach the typeface inside the program. A downloaded font is
        // lent to GDI for this process only while the pop-up is open.
        let windows_face = if p.g.has_system("Segoe UI Variable Text") { "Segoe UI Variable Text" } else { "Segoe UI" };
        let face = if lk.family == "Geist" { windows_face.to_string() } else {
            if !p.g.has_system(&lk.family) {
                for f in crate::sys::font_files() { let h = HSTRING::from(f.as_os_str()); if AddFontResourceExW(&h, FR_PRIVATE, None) > 0 { p.fonts.push(h); } }
            }
            lk.family.clone()
        };
        let make = |face: &str| CreateFontW(-((13.0 * s).round() as i32), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, &HSTRING::from(face));
        let measure = |font: HFONT| {
            let dc = GetDC(Some(hwnd));
            let old = SelectObject(dc, font.into());
            let mut tm = TEXTMETRICW::default();
            let h = if GetTextMetricsW(dc, &mut tm).as_bool() && tm.tmHeight > 0 { Some(tm.tmHeight as f32 / s) } else { None };
            SelectObject(dc, old);
            ReleaseDC(Some(hwnd), dc);
            h
        };
        p.font = make(&face);
        p.line_h = measure(p.font).unwrap_or(18.0);
        // A very tall typeface (some Nastaliq fonts) would not fit the 34-unit search box; type in the Windows face then.
        if p.line_h > 33.0 && face != windows_face {
            let _ = DeleteObject(p.font.into());
            p.font = make(windows_face);
            p.line_h = measure(p.font).unwrap_or(18.0).min(33.0);
        }

        let mut style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(if multiline { (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32 } else { ES_AUTOHSCROLL as u32 });
        if rtl { style |= WINDOW_STYLE(ES_RIGHT as u32); }
        let ex = if rtl { WS_EX_RTLREADING | WS_EX_RIGHT } else { WINDOW_EX_STYLE(0) };
        let (ex_, ey, ew, eh) = p.edit_rect();
        let Ok(edit) = CreateWindowExW(ex, w!("EDIT"), None, style, ex_, ey, ew, eh, Some(hwnd), None, Some(inst.into()), None) else {
            let _ = DestroyWindow(hwnd);
            cleanup(&mut p);
            return Done::Cancel;
        };
        p.edit = edit;
        SendMessageW(edit, WM_SETFONT, Some(WPARAM(p.font.0 as usize)), Some(LPARAM(0)));
        SendMessageW(edit, EM_SETLIMIT, Some(WPARAM(MAX_TEXT)), None);
        if !text.is_empty() {
            let _ = SetWindowTextW(edit, &HSTRING::from(to_box(text, multiline)));
            SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
        if let Kind::Prompt { lines, .. } = &mut p.kind { lines.1 = ((eh as f32 / s) / p.line_h).round().max(1.0) as i32; }
        if let Kind::Pick(l) = &mut p.kind { l.sel = l.rows.iter().position(|r| matches!(r, Row::Item(k) if l.items[*k].on)).or_else(|| step(&l.rows, None, 1)); }
        p.show_sel(true);
        p.sync_lines();

        let raw = Box::into_raw(p);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw as isize);
        let _ = ShowWindow(hwnd, SW_SHOW);
        // The dock never takes the keyboard (it is a no-activate window), so the pop-up asks for it itself. Windows
        // allows that because the click that opened it came to this program.
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(edit));
        SetTimer(Some(hwnd), 1, 150, None);

        let mut msg = MSG::default();
        loop {
            if !matches!((*raw).done, Done::No) { break; }
            let r = GetMessageW(&mut msg, None, 0, 0);
            if r.0 == 0 { PostQuitMessage(msg.wParam.0 as i32); (*raw).done = Done::Cancel; break; }
            if r.0 == -1 { (*raw).done = Done::Cancel; break; }
            if filter_msg(&mut *raw, &msg) { continue; }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            (*raw).sync_lines();
        }

        let _ = KillTimer(Some(hwnd), 1);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let mut p = Box::from_raw(raw);
        let _ = ShowWindow(hwnd, SW_HIDE);
        // Hand the keyboard back to whatever had it, so closing the pop-up doesn't leave the dock focused.
        if GetForegroundWindow() == hwnd && !p.before.is_invalid() && IsWindow(Some(p.before)).as_bool() && SetForegroundWindow(p.before).as_bool() {
            if let Ok(mut l) = LAST.lock() { *l = Some((std::time::Instant::now(), p.before.0 as isize)); }
        }
        let _ = DestroyWindow(hwnd);
        cleanup(&mut p);
        std::mem::replace(&mut p.done, Done::No)
    }
}
fn cleanup(p: &mut Pop) {
    unsafe {
        if !p.font.is_invalid() { let _ = DeleteObject(p.font.into()); }
        if !p.brush.is_invalid() { let _ = DeleteObject(p.brush.into()); }
        for f in p.fonts.drain(..) { let _ = RemoveFontResourceExW(&f, FR_PRIVATE.0, None); }
    }
}
/// The live test runs on a PC in use, where other programs come to the front at any time; it can ask the pop-ups
/// not to close when that happens.
fn stay() -> bool { cfg!(test) && std::env::var("PICKER_STAY").is_ok() }
/// Looks at each message before it is delivered. True when it was handled here and must not be delivered.
unsafe fn filter_msg(p: &mut Pop, m: &MSG) -> bool {
    let ours = m.hwnd == p.hwnd || IsChild(p.hwnd, m.hwnd).as_bool();
    match m.message {
        // A click anywhere else in this program (on the dock) closes the pop-up, as a menu would.
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_NCLBUTTONDOWN | WM_NCRBUTTONDOWN | WM_NCMBUTTONDOWN if !ours => { p.finish(false); true }
        WM_KEYDOWN | WM_SYSKEYDOWN if ours => {
            let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
            let key = VIRTUAL_KEY(m.wParam.0 as u16);
            let multiline = matches!(p.kind, Kind::Prompt { multiline: true, .. });
            match key {
                VK_ESCAPE => { p.finish(false); true }
                // No other control to move to, and a one-line box would only beep.
                VK_TAB if !multiline => true,
                VK_RETURN if !multiline || ctrl => { p.finish(true); true }
                VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT if matches!(p.kind, Kind::Pick(_)) => {
                    let page = (p.list_h() / 36.0).max(1.0) as i32;
                    let d = match key { VK_UP => -1, VK_DOWN => 1, VK_PRIOR => -page, _ => page };
                    if let Kind::Pick(l) = &mut p.kind { l.sel = step(&l.rows, l.sel, d); }
                    p.show_sel(false);
                    p.redraw();
                    true
                }
                _ => false,
            }
        }
        // The wheel scrolls the list wherever the pointer is over the pop-up, even though the search box has focus.
        WM_MOUSEWHEEL if ours && matches!(p.kind, Kind::Pick(_)) => {
            let d = (m.wParam.0 >> 16) as u16 as i16 as f32 / 120.0;
            p.scroll_by(-d * 96.0);
            true
        }
        _ => false,
    }
}
unsafe extern "system" fn wndproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Pop;
    if ptr.is_null() { return DefWindowProcW(h, m, wp, lp); }
    let p = &mut *ptr;
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            let (pw, ph) = (r.right - r.left, r.bottom - r.top);
            if pw > 0 && ph > 0 {
                p.paint(pw, ph);
                let _ = BitBlt(dc, 0, 0, pw, ph, Some(p.g.dc), 0, 0, SRCCOPY);
            }
            let _ = EndPaint(h, &ps);
            return LRESULT(0);
        }
        WM_CTLCOLOREDIT => {
            let dc = HDC(wp.0 as _);
            SetTextColor(dc, colorref(p.lk.ink));
            SetBkColor(dc, colorref(p.lk.field));
            return LRESULT(p.brush.0 as isize);
        }
        WM_COMMAND => {
            let code = (wp.0 >> 16) as u32 & 0xFFFF;
            if HWND(lp.0 as _) == p.edit {
                if code == EN_CHANGE { if matches!(p.kind, Kind::Pick(_)) { p.refilter(); } else { p.sync_lines(); } }
                if code == EN_VSCROLL { p.sync_lines(); }
            }
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let (x, y) = p.unit(lp);
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut tme);
            let (ok, cancel, by) = p.buttons();
            let line_h = p.line_h;
            let fh = p.field().3;
            match &mut p.kind {
                Kind::Pick(_) => {
                    if let Some(i) = p.row_at(y) { if let Kind::Pick(l) = &mut p.kind { if l.sel != Some(i) { l.sel = Some(i); p.redraw(); } } }
                }
                Kind::Prompt { hot, drag, lines, .. } => {
                    if let Some((y0, first)) = *drag {
                        // Dragging the thumb: one line per line-height of travel, scaled to the track.
                        let k = (lines.2 as f32 / ((fh - 12.0) / line_h).max(1.0)).max(1.0);
                        let want = first + ((y - y0) / line_h * k).round() as i32;
                        let by_lines = want - lines.0;
                        if by_lines != 0 { SendMessageW(p.edit, EM_LINESCROLL, Some(WPARAM(0)), Some(LPARAM(by_lines as isize))); }
                        p.sync_lines();
                        return LRESULT(0);
                    }
                    let now = if y >= by && y < by + 30.0 { if x >= ok && x < ok + 84.0 { 1 } else if x >= cancel && x < cancel + 84.0 { 2 } else { 0 } } else { 0 };
                    if now != *hot { *hot = now; p.redraw(); }
                }
            }
            return LRESULT(0);
        }
        WM_MOUSELEAVE => { if let Kind::Prompt { hot, .. } = &mut p.kind { if *hot != 0 { *hot = 0; p.redraw(); } } return LRESULT(0); }
        WM_LBUTTONDOWN => {
            let (x, y) = p.unit(lp);
            let (fx, fy, fw, fh) = p.field();
            let (ok_x, cancel_x, by) = p.buttons();
            match &mut p.kind {
                Kind::Pick(_) => {
                    if let Some(i) = p.row_at(y) { if let Kind::Pick(l) = &mut p.kind { l.sel = Some(i); } p.finish(true); }
                    else { let _ = SetFocus(Some(p.edit)); }
                }
                Kind::Prompt { drag, lines, multiline, .. } => {
                    let on = |bx: f32| x >= bx && x < bx + 84.0 && y >= by && y < by + 30.0;
                    if on(ok_x) { p.finish(true); } else if on(cancel_x) { p.finish(false); }
                    else if *multiline && x >= fx + fw - 16.0 && x < fx + fw && y >= fy && y < fy + fh && lines.2 > lines.1 {
                        *drag = Some((y, lines.0));
                        SetCapture(h);
                        p.redraw();
                    } else { let _ = SetFocus(Some(p.edit)); }
                }
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            if let Kind::Prompt { drag, .. } = &mut p.kind { if drag.take().is_some() { let _ = ReleaseCapture(); p.redraw(); } }
            return LRESULT(0);
        }
        WM_ACTIVATE => {
            if wp.0 & 0xFFFF == WA_INACTIVE as usize && !stay() {
                // Just after opening, a foreground change that was already on its way (such as the window a previous
                // pop-up handed the keyboard back to) can arrive late; take the keyboard back instead of closing.
                if p.ticks < 3 { let _ = PostMessageW(Some(h), WM_APP + 1, WPARAM(0), LPARAM(0)); }
                else if p.had { p.finish(false); }
            } else { p.had = true; let _ = SetFocus(Some(p.edit)); }
            return LRESULT(0);
        }
        WM_TIMER => {
            // Switching to another program closes the pop-up. Usually WM_ACTIVATE says so; this also covers the case
            // where Windows refused to give the pop-up the keyboard in the first place.
            // Activation settles asynchronously, so the first few ticks only note which window is in front.
            let fg = GetForegroundWindow();
            p.ticks += 1;
            if stay() { return LRESULT(0); }
            if fg == h { p.had = true; }
            else if p.had { p.finish(false); }
            else if p.ticks <= 3 { p.watch = fg; }
            else if fg != p.watch && !fg.is_invalid() { p.finish(false); }
            return LRESULT(0);
        }
        WM_CLOSE => { p.finish(false); return LRESULT(0); }
        m if m == WM_APP + 1 => { let _ = SetForegroundWindow(h); let _ = SetFocus(Some(p.edit)); return LRESULT(0); }
        _ => {}
    }
    DefWindowProcW(h, m, wp, lp)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    fn keys(v: &[(&str, &str)]) -> Vec<(String, String)> { v.iter().map(|(a, b)| (a.to_lowercase(), b.to_lowercase())).collect() }

    #[test]
    fn filters_in_label_and_hint_case_insensitively() {
        let k = keys(&[("Noto Nastaliq Urdu", "Nastaliq"), ("Gulzar", "Nastaliq, lighter"), ("Segoe UI", "Windows default"), ("Inter", "")]);
        let heads = vec![(0, "Recommended".to_string()), (2, "On this PC".to_string())];
        assert_eq!(filter(&k, &heads, ""), vec![Row::Head(0), Row::Item(0), Row::Item(1), Row::Head(1), Row::Item(2), Row::Item(3)]);
        assert_eq!(filter(&k, &heads, "NASTA"), vec![Row::Head(0), Row::Item(0), Row::Item(1)]);
        assert_eq!(filter(&k, &heads, "windows"), vec![Row::Head(1), Row::Item(2)]);
        assert_eq!(filter(&k, &heads, "  inter "), vec![Row::Head(1), Row::Item(3)]);
        assert!(filter(&k, &heads, "zzz").is_empty());
        // Non-Latin text matches too, and a heading past the end of the items is ignored.
        let k = keys(&[("Ελληνικά", ""), ("ÉCOLE", "")]);
        assert_eq!(filter(&k, &[(5, "x".into())], "école"), vec![Row::Item(1)]);
        assert_eq!(filter(&k, &[], "λλη"), vec![Row::Item(0)]);
    }
    #[test]
    fn keys_step_over_headings() {
        let rows = vec![Row::Head(0), Row::Item(0), Row::Item(1), Row::Head(1), Row::Item(2)];
        assert_eq!(step(&rows, None, 1), Some(1));
        assert_eq!(step(&rows, None, -1), Some(4));
        assert_eq!(step(&rows, Some(2), 1), Some(4));
        assert_eq!(step(&rows, Some(4), 1), Some(4));
        assert_eq!(step(&rows, Some(1), -1), Some(1));
        assert_eq!(step(&rows, Some(1), 50), Some(4));
        assert_eq!(step(&rows, Some(4), -50), Some(1));
        assert_eq!(step(&[Row::Head(0)], None, 1), None);
        assert_eq!(step(&[], Some(3), 1), None);
    }
    #[test]
    fn row_heights() {
        let items = vec![Choice { label: "a".into(), ..Default::default() }, Choice { label: "b".into(), hint: "h".into(), on: true }];
        assert_eq!(tops(&[Row::Head(0), Row::Item(0), Row::Item(1), Row::Item(9)], &items), vec![0.0, 28.0, 60.0, 104.0, 136.0]);
        assert_eq!(tops(&[], &items), vec![0.0]);
    }
    #[test]
    fn stays_inside_the_work_area() {
        let wa = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        assert_eq!(place(500, 300, 300, 400, wa, false, 8), (484, 308));
        assert_eq!(place(500, 300, 300, 400, wa, true, 8), (216, 308));
        // Near the bottom it opens above the pointer; near the right edge it moves in.
        assert_eq!(place(1910, 900, 300, 400, wa, false, 8), (1612, 492));
        assert_eq!(place(5, 5, 300, 400, wa, true, 8), (8, 13));
        // Taller than the screen: pinned to the top.
        assert_eq!(place(100, 100, 300, 2000, wa, false, 8).1, 8);
        // A second monitor to the left, at negative coordinates.
        let left = RECT { left: -1280, top: 0, right: 0, bottom: 1024 };
        assert_eq!(place(-10, 50, 300, 400, left, false, 8), (-308, 58));
    }
    #[test]
    fn text_box_conversions() {
        assert_eq!(to_box("a\nb\r\nc", true), "a\r\nb\r\nc");
        assert_eq!(to_box("a\nb", false), "a b");
        assert_eq!(from_box("a\r\nb"), "a\nb");
        let long: String = "é".repeat(MAX_TEXT + 50);
        assert_eq!(to_box(&long, false).chars().count(), MAX_TEXT);
        assert_eq!(from_box(&long).chars().count(), MAX_TEXT);
        assert_eq!(colorref(0xFF112233).0, 0x00332211);
    }

    #[link(name = "user32")]
    extern "system" { fn PrintWindow(h: HWND, dc: HDC, flags: u32) -> BOOL; }
    /// Saves a picture of the window to the temp folder as picker-<name>.bmp.
    pub(crate) fn shot(h: HWND, name: &str) {
        unsafe {
            let mut r = RECT::default();
            let _ = GetWindowRect(h, &mut r);
            let (w, ht) = (r.right - r.left, r.bottom - r.top);
            let dc = CreateCompatibleDC(None);
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -ht, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let Ok(b) = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0) else { return };
            SelectObject(dc, b.into());
            let _ = PrintWindow(h, dc, 2);
            let px = std::slice::from_raw_parts(bits as *const u8, (w * ht * 4) as usize);
            let mut f = vec![];
            let size = 54 + px.len() as u32;
            f.extend(b"BM"); f.extend(size.to_le_bytes()); f.extend([0u8; 4]); f.extend(54u32.to_le_bytes());
            f.extend(40u32.to_le_bytes()); f.extend(w.to_le_bytes()); f.extend((-ht).to_le_bytes()); f.extend(1u16.to_le_bytes()); f.extend(32u16.to_le_bytes());
            f.extend([0u8; 24]); f.extend(px);
            let out = std::env::temp_dir().join(format!("picker-{name}.bmp"));
            let _ = std::fs::write(&out, f);
            println!("saved {}", out.display());
            let _ = DeleteObject(b.into());
            let _ = DeleteDC(dc);
        }
    }
    /// Finds our pop-up, takes its picture, then sends it messages from another thread: keys and the wheel go to the
    /// text box, mouse messages to the window with (x, y) in dock units of a list `w` units wide.
    pub(crate) fn drive(name: &'static str, w: f32, keys: Vec<(u32, usize, (f32, f32))>) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || unsafe {
            let mut h = HWND::default();
            for _ in 0..50 { std::thread::sleep(std::time::Duration::from_millis(100)); if let Ok(f) = FindWindowW(w!("SidebarDockPopup"), None) { h = f; break; } }
            assert!(!h.is_invalid(), "no pop-up");
            let edit = FindWindowExW(Some(h), None, w!("EDIT"), None).unwrap_or_default();
            std::thread::sleep(std::time::Duration::from_millis(300));
            shot(h, &format!("{name}-open"));
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            let s = r.right as f32 / w;
            for (i, (m, k, (x, y))) in keys.iter().enumerate() {
                let to = if matches!(*m, WM_MOUSEMOVE | WM_LBUTTONDOWN) { h } else { edit };
                let lp = ((y * s) as isize) << 16 | ((x * s) as isize & 0xFFFF);
                let _ = PostMessageW(Some(to), *m, WPARAM(*k), LPARAM(lp));
                std::thread::sleep(std::time::Duration::from_millis(60));
                if i + 2 == keys.len() { std::thread::sleep(std::time::Duration::from_millis(300)); shot(h, &format!("{name}-typed")); }
            }
        })
    }

    /// Opens both windows for real and drives them with posted keys; saves a screenshot of each to the temp folder.
    /// Run by hand: `cargo test picker::tests::live -- --ignored --nocapture`. PICKER_RTL, PICKER_LIGHT, PICKER_HC,
    /// PICKER_DPI (per-monitor awareness) and PICKER_SCALE=1.5 change how it looks; PICKER_STAY=1 keeps the pop-ups
    /// open when another program comes to the front meanwhile.
    #[test]
    #[ignore]
    fn live() {
        let k = |m: u32, c: usize| (m, c, (0.0f32, 0.0f32));
        let rtl = std::env::var("PICKER_RTL").is_ok();
        if rtl { crate::i18n::set("ur", false); }
        if std::env::var("PICKER_DPI").is_ok() { unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); } }
        let mut th = Theme::default();
        (th.ink, th.ink2, th.dim, th.accent, th.on_accent) = (0xFFF3F6F9, 0xFFA9B4C1, 0xFF8D99A8, 0xFF4F9EF5, 0xFF08121F);
        if std::env::var("PICKER_LIGHT").is_ok() { th.light = true; (th.ink, th.ink2, th.dim, th.accent, th.on_accent) = (0xFF141A22, 0xFF4A5766, 0xFF667383, 0xFF3D7BBF, !0); }
        if std::env::var("PICKER_HC").is_ok() { (th.hc, th.flat) = (true, true); (th.ink, th.ink2, th.dim, th.accent, th.on_accent) = (!0, !0, !0, 0xFFFFE600, 0xFF000000); }
        set_style(&th, "Geist", rtl);
        let items: Vec<Choice> = ["Noto Nastaliq Urdu", "Gulzar", "Noto Sans Arabic", "Segoe UI", "Tahoma", "Inter", "Roboto", "Open Sans", "Lato", "Montserrat", "Poppins", "Oswald", "Raleway"]
            .iter().enumerate().map(|(i, s)| Choice { label: s.to_string(), hint: if i < 5 { "A short hint".into() } else { String::new() }, on: i == 1 }).collect();
        let heads = vec![(0, "Recommended".to_string()), (3, "Already on this PC".to_string()), (5, "More".to_string())];
        let faces: Vec<String> = ["", "", "", "Segoe UI", "Tahoma"].iter().map(|s| s.to_string()).collect();
        let x = Extra { heads: &heads, faces: &faces, sample: "اوقاتِ نماز 5:05", search: "Search fonts" };
        // Type "an" (Noto Sans Arabic and Open Sans match), then Down and Enter.
        let d = drive("pick", PICK_W, vec![k(WM_CHAR, 'a' as usize), k(WM_CHAR, 'n' as usize), k(WM_KEYDOWN, VK_DOWN.0 as usize), k(WM_KEYDOWN, VK_RETURN.0 as usize)]);
        let got = pick_with(HWND::default(), "Font", &items, &x);
        d.join().unwrap();
        assert_eq!(got, Some(7), "Noto Sans Arabic, then Open Sans");

        // The pointer: the first row under the first heading is at y 106..150 (title 38, search 34 + 6, heading 28).
        let d = drive("mouse", PICK_W, vec![(WM_MOUSEMOVE, 0, (100.0, 120.0)), (WM_MOUSEMOVE, 0, (100.0, 121.0)), (WM_LBUTTONDOWN, 1, (100.0, 121.0))]);
        let got = pick_with(HWND::default(), "Font", &items, &x);
        d.join().unwrap();
        assert_eq!(got, Some(0), "a click chooses the row under the pointer");

        // The wheel scrolls (the picture before Escape shows it), and Escape cancels.
        let wheel = ((-120i16) as u16 as usize) << 16;
        let d = drive("wheel", PICK_W, vec![k(WM_MOUSEWHEEL, wheel), k(WM_MOUSEWHEEL, wheel), k(WM_KEYDOWN, VK_ESCAPE.0 as usize)]);
        assert_eq!(pick_with(HWND::default(), "Font", &items, &x), None);
        d.join().unwrap();

        // A click on another window of this program (the dock, in real use) closes the list.
        let other = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WS_POPUP, 0, 0, 10, 10, None, None, None, None) }.unwrap();
        let o = other.0 as usize;
        let d = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(800));
            unsafe { let _ = PostMessageW(Some(HWND(o as _)), WM_LBUTTONDOWN, WPARAM(1), LPARAM(0)); }
        });
        assert_eq!(pick_with(HWND::default(), "Font", &items, &x), None);
        d.join().unwrap();
        unsafe { let _ = DestroyWindow(other); }

        let d = drive("prompt", PROMPT_W, vec![k(WM_CHAR, 'H' as usize), k(WM_CHAR, 'i' as usize), k(WM_KEYDOWN, VK_RETURN.0 as usize)]);
        let got = prompt(HWND::default(), "Rename", "", false);
        d.join().unwrap();
        assert_eq!(got.as_deref(), Some("Hi"));

        // Several lines: the typing replaces the selected starting text, a posted Enter only adds a line (Ctrl is not
        // down), and a click on OK (mirrored when right to left) finishes.
        let mut keys = vec![];
        for c in "line one\rline two\rline three\rfour\rfive\rsix\rseven\reight\rnine".chars() { keys.push(k(WM_CHAR, c as usize)); }
        keys.push(k(WM_KEYDOWN, VK_RETURN.0 as usize));
        let ok = (if rtl { PROMPT_W - 280.0 } else { 280.0 }, 215.0);
        keys.extend([(WM_MOUSEMOVE, 0, ok), (WM_LBUTTONDOWN, 1, ok)]);
        let d = drive("notes", PROMPT_W, keys);
        let got = prompt(HWND::default(), "Note", "first\nsecond", true);
        d.join().unwrap();
        assert_eq!(got.as_deref(), Some("line one\nline two\nline three\nfour\nfive\nsix\nseven\neight\nnine\n"));

        let d = drive("esc", PROMPT_W, vec![k(WM_CHAR, 'x' as usize), k(WM_KEYDOWN, VK_ESCAPE.0 as usize)]);
        assert_eq!(prompt(HWND::default(), "Note", "kept", true), None);
        d.join().unwrap();
    }
}
