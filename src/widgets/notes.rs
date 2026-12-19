//! Notes: a few lines of the user's own text, edited in a pop-up box with one click.
use super::*;

/// The note's lines for one width, kept so the text is measured again only when it, the width or the typeface changes.
struct Wrapped { text: String, w: f32, font: String, lines: Vec<String>, more: bool }

#[derive(Default)]
pub struct State { cache: Vec<Wrapped>, w: f32 }

pub static SPEC: Spec = Spec { id: "notes", name: "Notes", height, paint, click, tick: no_tick, data: no_data, settings: no_settings, animated: still };
const KIND: usize = NOTES;
const KEY: &str = "notes.text";
/// The longest note kept, in characters: enough for a shopping list, small enough for the settings file.
const MAX: usize = 4000;
/// The most lines ever shown (on a large card); the note is measured no further than this.
const MAXL: usize = 16;
const SAMPLE: &str = "Buy milk on the way home\nCall Ahmed about Friday";

/// Line height: right-to-left scripts such as Urdu stand taller than Latin text.
fn lh(a: &App) -> f32 { if a.g.is_rtl() { 21.0 } else { 17.0 } }

fn note(a: &App) -> String {
    match a.kv(KEY) { Some(s) => s.to_string(), None if a.demo => SAMPLE.to_string(), None => String::new() }
}

/// How many lines a card shows for a note of `n` lines: it grows with the text, within limits, so a short note does
/// not leave an empty card and a long one does not take over the dock.
fn rows(n: usize, size: Size) -> usize {
    match size { Size::S => 2, Size::M => n.clamp(2, 8), Size::L => n.clamp(5, MAXL) }
}

/// What the user typed, made ready to keep: Windows line ends become plain ones, trailing space goes, and the note is
/// cut to `MAX` characters.
fn clean(s: &str) -> String {
    let s = s.replace("\r\n", "\n").replace('\r', "\n");
    s.trim_end().chars().take(MAX).collect::<String>().trim_end().to_string()
}

/// Breaks text into lines no wider than `w`, keeping the writer's own line breaks. Stops after `cap` lines; the second
/// value is true when text was left over. A word too long for a line is broken where it reaches the edge.
fn wrap(s: &str, w: f32, cap: usize, measure: &mut dyn FnMut(&str) -> f32) -> (Vec<String>, bool) {
    let mut lines: Vec<String> = Vec::new();
    // One line more than asked for is collected, to learn whether anything is left over.
    let full = |l: &Vec<String>| l.len() > cap;
    'paras: for para in s.trim_end().split('\n') {
        let (mut cur, start) = (String::new(), lines.len());
        for word in para.split_whitespace() {
            let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if measure(&cand) <= w { cur = cand; continue; }
            if !cur.is_empty() { lines.push(std::mem::take(&mut cur)); if full(&lines) { break 'paras; } }
            let mut rest = word;
            while !rest.is_empty() && measure(rest) > w {
                let cut = fit(rest, w, measure);
                lines.push(rest[..cut].to_string());
                if full(&lines) { break 'paras; }
                rest = &rest[cut..];
            }
            cur = rest.to_string();
        }
        // A blank line is kept as one; a word broken to the very end leaves nothing more to add.
        if !cur.is_empty() || lines.len() == start { lines.push(cur); }
        if full(&lines) { break; }
    }
    let more = lines.len() > cap;
    lines.truncate(cap);
    (lines, more)
}

/// The byte length of the longest start of `s` that fits in `w`: at least one character, so wrapping always moves on.
fn fit(s: &str, w: f32, measure: &mut dyn FnMut(&str) -> f32) -> usize {
    let ends: Vec<usize> = s.char_indices().map(|(i, c)| i + c.len_utf8()).collect();
    let (mut lo, mut hi) = (0, ends.len().saturating_sub(1));
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        if measure(&s[..ends[mid]]) <= w { lo = mid } else { hi = mid - 1 }
    }
    ends.get(lo).copied().unwrap_or(s.len())
}

/// A rough width for text not measured yet: used only for the height of a card before its first paint.
fn guess(s: &str) -> f32 { s.chars().count() as f32 * BODY * 0.53 }

/// The note's lines at width `w`, measured with the dock's typeface; remembered for the next paint.
fn lines(a: &mut App, text: &str, w: f32) -> (Vec<String>, bool) {
    let font = a.cfg.font();
    if let Some(c) = a.ws.notes.cache.iter().find(|c| c.text == text && c.w == w && c.font == font) { return (c.lines.clone(), c.more); }
    let g = &mut a.g;
    let (l, more) = wrap(text, w, MAXL, &mut |s| g.width(s, BODY, 400));
    let cache = &mut a.ws.notes.cache;
    // A small card and a wide one can both be on screen in turn: keep one entry per width.
    cache.retain(|c| c.w != w && c.text == text);
    cache.push(Wrapped { text: text.to_string(), w, font, lines: l.clone(), more });
    (l, more)
}

/// The number of lines the note takes at card width `w`, for the card's height.
fn count(a: &App, text: &str, w: f32) -> usize {
    if text.trim().is_empty() { return 1; }
    let iw = w - 24.0;
    let font = a.cfg.font();
    match a.ws.notes.cache.iter().find(|c| c.text == text && c.w == iw && c.font == font) {
        Some(c) => c.lines.len() + c.more as usize,
        None => { let (l, more) = wrap(text, iw, MAXL, &mut guess); l.len() + more as usize }
    }
}

fn height(a: &App, size: Size, w: f32) -> f32 {
    if size == Size::S { return 62.0; }
    29.0 + rows(count(a, &note(a), w), size) as f32 * lh(a) + 9.0
}

fn paint(a: &mut App, r: R, size: Size) {
    a.card(r);
    let (ink, ink2, dim) = (a.th.ink, a.th.ink2, a.th.dim);
    let text = note(a);
    let empty = text.trim().is_empty();
    let hot = a.wz(KIND, 1, r.x, r.y, r.w, r.h);
    let lh = lh(a);
    if size == Size::S {
        let (x, w) = (r.x + 10.0, r.w - 20.0);
        a.g.text(t("Notes"), x, r.y + 7.0, w, 16.0, META, 400, ink2, Al::L);
        let top = r.y + if lh > 17.0 { 22.0 } else { 24.0 };
        let lh = if lh > 17.0 { 18.0 } else { 16.0 };
        if empty { a.g.text(t("Click to write a note"), x, top, w, lh, BODY, 400, dim, Al::L); return; }
        let (l, more) = lines(a, &text, w);
        draw(a, &l, more, 2, x, top, w, lh, ink);
        return;
    }
    let (ix, iw) = (r.x + 12.0, r.w - 24.0);
    a.g.text(t("Notes"), ix, r.y + 8.0, iw - 24.0, 18.0, BODY, 600, ink, Al::L);
    // A pencil while the pointer is on the card says that a click edits the note.
    if hot { a.g.icon('\u{E70F}', ix + iw - 16.0, r.y + 8.0, 16.0, 18.0, 11.0, ink2); }
    let top = r.y + 29.0;
    if empty { a.g.text(t("Click to write a note"), ix, top, iw, lh, BODY, 400, dim, Al::L); return; }
    a.ws.notes.w = iw;
    let (l, more) = lines(a, &text, iw);
    // The height may have been worked out from a guess before the text was first measured: show what fits.
    let fits = (((r.h - 38.0) / lh).floor().max(1.0)) as usize;
    draw(a, &l, more, fits, ix, top, iw, lh, ink);
}

/// Up to `max` lines from `top`; when text is left over the last one ends with "…".
fn draw(a: &mut App, l: &[String], more: bool, max: usize, x: f32, top: f32, w: f32, lh: f32, c: Argb) {
    let k = l.len().min(max);
    for (i, s) in l.iter().take(k).enumerate() {
        let last = i + 1 == k && (more || l.len() > k);
        let s = if last { format!("{}\u{2026}", s.trim_end()) } else { s.clone() };
        a.g.text(&s, x, top + i as f32 * lh, w, lh, BODY, 400, c, Al::L);
    }
}

fn click(a: &mut App, code: u32) {
    if code != 1 { return; }
    let text = note(a);
    // None means the box could not be shown or was cancelled: leave the note as it is.
    let Some(s) = a.prompt(t("Notes"), &text, true) else { return };
    let s = clean(&s);
    if s.is_empty() { a.del_kv(KEY); } else { a.set_kv(KEY, &s); }
    // Measure the new text now, so the card has its right height on the very next paint.
    let w = a.ws.notes.w;
    if w > 0.0 && !s.is_empty() { lines(a, &s, w); }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Every character is 1 wide, so widths are character counts.
    fn chars(s: &str) -> f32 { s.chars().count() as f32 }
    fn w(s: &str, width: f32, cap: usize) -> (Vec<String>, bool) { wrap(s, width, cap, &mut chars) }

    #[test]
    fn wraps_at_words() {
        assert_eq!(w("Buy milk on the way home", 10.0, 9), (vec!["Buy milk".into(), "on the way".into(), "home".into()], false));
        assert_eq!(w("one two", 20.0, 9), (vec!["one two".into()], false));
        assert_eq!(w("", 20.0, 9), (vec!["".into()], false));
    }
    #[test]
    fn keeps_line_breaks_and_blank_lines() {
        assert_eq!(w("a\n\nb", 20.0, 9).0, vec!["a", "", "b"]);
        assert_eq!(w(SAMPLE, 40.0, 9).0, vec!["Buy milk on the way home", "Call Ahmed about Friday"]);
        // Trailing blank lines do not make the card taller.
        assert_eq!(w("a\n\n\n", 20.0, 9).0, vec!["a"]);
    }
    #[test]
    fn breaks_long_words() {
        assert_eq!(w("abcdefghij", 4.0, 9).0, vec!["abcd", "efgh", "ij"]);
        assert_eq!(w("x abcdefgh y", 4.0, 9).0, vec!["x", "abcd", "efgh", "y"]);
        // Letters wider than the line still move on, one per line.
        assert_eq!(w("abc", 0.5, 9).0, vec!["a", "b", "c"]);
        assert_eq!(w("abc", -1.0, 9).0, vec!["a", "b", "c"]);
        // Multi-byte letters are never split.
        assert_eq!(w("ابتثجح", 4.0, 9).0, vec!["ابتث", "جح"]);
    }
    #[test]
    fn stops_at_the_cap() {
        assert_eq!(w("a\nb\nc", 9.0, 2), (vec!["a".into(), "b".into()], true));
        assert_eq!(w("a\nb", 9.0, 2), (vec!["a".into(), "b".into()], false));
        assert_eq!(w("abcdefghijkl", 4.0, 2), (vec!["abcd".into(), "efgh".into()], true));
        let long = "word ".repeat(2000);
        let (l, more) = w(&long, 30.0, MAXL);
        assert_eq!(l.len(), MAXL);
        assert!(more);
    }
    #[test]
    fn card_grows_within_limits() {
        assert_eq!(rows(1, Size::M), 2);
        assert_eq!(rows(5, Size::M), 5);
        assert_eq!(rows(30, Size::M), 8);
        assert_eq!(rows(1, Size::L), 5);
        assert_eq!(rows(30, Size::L), MAXL);
        assert_eq!(rows(9, Size::S), 2);
        for n in 0..40 { assert!(rows(n, Size::L) >= rows(n, Size::M)); }
    }
    #[test]
    fn cleans_what_was_typed() {
        assert_eq!(clean("a\r\nb\rc  \r\n\r\n"), "a\nb\nc");
        assert_eq!(clean("   "), "");
        assert_eq!(clean(&"é".repeat(MAX + 50)).chars().count(), MAX);
        assert_eq!(clean(&"ب".repeat(MAX + 1)), "ب".repeat(MAX));
    }
    #[test]
    fn fit_finds_the_longest_start() {
        assert_eq!(fit("abcdef", 3.0, &mut chars), 3);
        assert_eq!(fit("abcdef", 0.0, &mut chars), 1);
        assert_eq!(fit("éé", 1.0, &mut chars), 2);
        assert_eq!(fit("", 5.0, &mut chars), 0);
    }
}
