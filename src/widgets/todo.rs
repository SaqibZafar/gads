//! To-do: a short list of tasks to tick off, kept in the settings file.
use super::*;

#[derive(Default)]
pub struct State {}

pub static SPEC: Spec = Spec { id: "todo", name: "To-do", height, paint, click, tick: no_tick, data: no_data, settings: no_settings, animated: still };
const KIND: usize = TODO;
const KEY: &str = "todo.items";
/// Limits that keep the settings file small and the list something a person reads at a glance.
const MAX_ITEMS: usize = 100;
const MAX_LEN: usize = 200;
/// Click codes: adding, clearing finished tasks, and a task's checkbox or text (plus its place in the list).
const ADD: u32 = 1;
const CLEAR: u32 = 2;
const TOGGLE: u32 = 1000;
const EDIT: u32 = 2000;
/// Rows on a medium and a large card, not counting the "Add a task" row.
const ROWS_M: usize = 5;
const ROWS_L: usize = 12;
const RH: f32 = 22.0;

#[derive(Clone, Debug, PartialEq)]
struct Item { text: String, done: bool }

/// A task's text made safe to keep: no line breaks or other control characters (a line break separates tasks in the
/// settings value), spaces collapsed, and at most `MAX_LEN` characters.
fn clean(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_LEN).collect()
}

/// One task per line, each starting with 1 when it is done and 0 when it is not. Task text never holds a line break
/// (`clean` turns them into spaces), and the settings file writes line breaks as \n, so any text survives.
fn encode(items: &[Item]) -> String {
    items.iter().take(MAX_ITEMS).map(|i| format!("{}{}", if i.done { '1' } else { '0' }, clean(&i.text))).collect::<Vec<_>>().join("\n")
}

/// The reverse of `encode`. Anything else (a line edited by hand, an empty line) is read as well as it can be and
/// never fails: a line with no 0 or 1 in front is an unfinished task, and empty tasks are dropped.
fn decode(s: &str) -> Vec<Item> {
    s.split('\n').filter_map(|l| {
        let (done, rest) = match l.as_bytes().first() { Some(b'1') => (true, &l[1..]), Some(b'0') => (false, &l[1..]), _ => (false, l) };
        let text = clean(rest);
        (!text.is_empty()).then_some(Item { text, done })
    }).take(MAX_ITEMS).collect()
}

fn sample() -> Vec<Item> {
    [("Renew car insurance", true), ("Send invoice to Bilal", false), ("Book flight for January", false)]
        .into_iter().map(|(t, d)| Item { text: t.into(), done: d }).collect()
}

fn items(a: &App) -> Vec<Item> {
    match a.kv(KEY) { Some(s) => decode(s), None if a.demo => sample(), None => vec![] }
}

fn save(a: &mut App, items: &[Item]) {
    if items.is_empty() { a.del_kv(KEY); } else { let s = encode(items); a.set_kv(KEY, &s); }
}

/// Which tasks get a row when there are more than `cap`: unfinished ones first, then finished ones, always shown in
/// the list's own order.
fn visible(items: &[Item], cap: usize) -> Vec<usize> {
    if items.len() <= cap { return (0..items.len()).collect(); }
    let mut v: Vec<usize> = (0..items.len()).filter(|&i| !items[i].done).take(cap).collect();
    let room = cap - v.len();
    v.extend((0..items.len()).filter(|&i| items[i].done).take(room));
    v.sort_unstable();
    v
}

fn rows(n: usize, size: Size) -> usize {
    match size { Size::S => 0, Size::M => n.clamp(1, ROWS_M), Size::L => n.clamp(4, ROWS_L) }
}

fn height(a: &App, size: Size, _w: f32) -> f32 {
    if size == Size::S { return 62.0; }
    29.0 + (rows(items(a).len(), size) + 1) as f32 * RH + 7.0
}

/// The 14 x 14 checkbox: an outline when open, an accent square with a tick when done.
fn checkbox(a: &mut App, x: f32, y: f32, done: bool, hot: bool) {
    let th = a.th;
    if done {
        a.g.fill(x, y, 14.0, 14.0, 4.0, th.accent);
        // A tick reads the same way in every language, so it is not mirrored.
        let k = a.g.ltr(x, 14.0);
        let p = |px: f32, py: f32| v(x + 2.5 + px * 0.9, y + 2.5 + py * 0.9);
        a.g.line(&[p(1.5, 5.2), p(3.8, 7.5), p(8.5, 2.5)], th.on_accent, 1.8, None);
        a.g.unltr(k);
    } else {
        a.g.stroke(x, y, 14.0, 14.0, 4.0, if hot { th.ink2 } else { th.dim }, 1.5);
    }
}

fn left(open: usize) -> String { if open == 0 { t("All done").to_string() } else { n(&tf("{0} left", &[&open.to_string()])) } }

fn paint(a: &mut App, r: R, size: Size) {
    a.card(r);
    let th = a.th;
    let list = items(a);
    let open = list.iter().filter(|i| !i.done).count();
    if size == Size::S {
        let x = r.x + 10.0;
        // The text keeps the tile's 10 inset on its trailing side too.
        let (tx, tw) = (x + 23.0, r.w - 43.0);
        if let Some(i) = list.iter().position(|i| !i.done) {
            // The checkbox and the text have zones side by side that do not overlap, so a click does what it shows.
            let hot = a.wz(KIND, TOGGLE + i as u32, r.x, r.y, tx - 1.0 - r.x, r.h);
            // Centred on the two lines beside it, as in the mockup.
            checkbox(a, x, r.y + 24.0, false, hot);
            let hot = a.wz(KIND, EDIT + i as u32, tx - 1.0, r.y, r.x + r.w - (tx - 1.0), r.h);
            a.g.text(&list[i].text, tx, r.y + 12.0, tw, 18.0, BODY, 600, if hot { th.link } else { th.ink }, Al::L);
            a.g.text(&left(open), tx, r.y + 31.0, tw, 16.0, META, 400, th.ink2, Al::L);
        } else {
            // Nothing left to do: the tile offers a new task instead.
            let hot = a.wz(KIND, ADD, r.x, r.y, r.w, r.h);
            a.g.icon('\u{E710}', x, r.y + 24.0, 14.0, 14.0, 10.0, if hot { th.ink } else { th.link });
            a.g.text(t("Add a task"), tx, r.y + 12.0, tw, 18.0, BODY, 600, if hot { th.link } else { th.ink }, Al::L);
            let sub = if list.is_empty() { t("To-do").to_string() } else { left(0) };
            a.g.text(&sub, tx, r.y + 31.0, tw, 16.0, META, 400, th.ink2, Al::L);
        }
        return;
    }
    let (ix, iw, y) = (r.x + 12.0, r.w - 24.0, r.y);
    // Trailing side of the title row: how many are left, and a link to clear finished tasks when there are any.
    let mut end = ix + iw;
    if list.iter().any(|i| i.done) {
        let label = t("Clear finished");
        let lw = a.g.width(label, META, 600);
        let hot = a.wz(KIND, CLEAR, end - lw - 5.0, y + 5.0, lw + 10.0, 24.0);
        a.g.text(label, end - lw - 2.0, y + 9.0, lw + 4.0, 16.0, META, 600, if hot { th.ink } else { th.link }, Al::R);
        end -= lw + 14.0;
    }
    let count = if list.is_empty() { String::new() } else { left(open) };
    let cw = a.g.width(&count, META, 400);
    a.g.text(&count, end - cw - 2.0, y + 9.0, cw + 4.0, 16.0, META, 400, th.ink2, Al::R);
    a.g.text(t("To-do"), ix, y + 8.0, (end - cw - 8.0 - ix).max(20.0), 18.0, BODY, 600, th.ink, Al::L);

    // As many rows as the card has room for, so a height worked out with other settings never spills over.
    let room = (((r.h - 36.0) / RH).floor() as usize).saturating_sub(1).max(1);
    let cap = room.min(if size == Size::L { ROWS_L } else { ROWS_M });
    let shown = visible(&list, cap);
    let (tx, tw) = (ix + 22.0, iw - 22.0);
    for (row, &i) in shown.iter().enumerate() {
        let ry = y + 29.0 + row as f32 * RH;
        let it = &list[i];
        let hot_box = a.wz(KIND, TOGGLE + i as u32, ix - 6.0, ry, 26.0, RH);
        let hot_text = a.wz(KIND, EDIT + i as u32, tx - 2.0, ry, tw + 2.0, RH);
        if hot_text { a.g.fill(tx - 5.0, ry + 1.0, tw + 9.0, RH - 2.0, 5.0, th.hover); }
        checkbox(a, ix, ry + 4.0, it.done, hot_box);
        let c = if it.done { th.dim } else { th.ink };
        a.g.text(&it.text, tx, ry, tw, RH, BODY, 400, c, Al::L);
        if it.done {
            let sw = a.g.width(&it.text, BODY, 400).min(tw);
            a.g.fill(tx, ry + RH / 2.0, sw, 1.0, 0.0, c);
        }
    }
    let ry = y + 29.0 + shown.len() as f32 * RH;
    let hidden = list.len() - shown.len();
    let mut aw = tw;
    if hidden > 0 {
        let more = n(&tf("{0} more", &[&hidden.to_string()]));
        let mw = a.g.width(&more, META, 400);
        a.g.text(&more, ix + iw - mw - 2.0, ry, mw + 4.0, RH, META, 400, th.dim, Al::R);
        aw -= mw + 10.0;
    }
    if list.len() >= MAX_ITEMS {
        a.g.text(t("The list is full"), tx, ry, aw, RH, BODY, 400, th.dim, Al::L);
    } else {
        let label = t("Add a task");
        let lw = a.g.width(label, BODY, 400).min(aw);
        let hot = a.wz(KIND, ADD, ix - 6.0, ry, lw + 34.0, RH);
        let c = if hot { th.ink } else { th.link };
        a.g.icon('\u{E710}', ix, ry + 4.0, 14.0, 14.0, 10.0, c);
        a.g.text(label, tx, ry, aw, RH, BODY, 400, c, Al::L);
    }
}

fn click(a: &mut App, code: u32) {
    let mut list = items(a);
    match code {
        ADD => {
            if list.len() >= MAX_ITEMS { return; }
            // None means the box could not be shown or was cancelled: change nothing.
            let Some(s) = a.prompt(t("Add a task"), "", false) else { return };
            let text = clean(&s);
            if text.is_empty() { return; }
            // Read the list again: it may have changed while the box was open, and those changes must not be lost.
            list = items(a);
            if list.len() >= MAX_ITEMS { return; }
            list.push(Item { text, done: false });
        }
        CLEAR => list.retain(|i| !i.done),
        c if (TOGGLE..TOGGLE + MAX_ITEMS as u32).contains(&c) => {
            let Some(it) = list.get_mut((c - TOGGLE) as usize) else { return };
            it.done = !it.done;
        }
        c if (EDIT..EDIT + MAX_ITEMS as u32).contains(&c) => {
            let i = (c - EDIT) as usize;
            let Some(old) = list.get(i).map(|i| i.text.clone()) else { return };
            let Some(s) = a.prompt(t("To-do"), &old, false) else { return };
            // The list may have been changed elsewhere while the box was open: only edit the same task.
            let mut list = items(a);
            if list.get(i).map(|x| &x.text) != Some(&old) { return; }
            let text = clean(&s);
            if text.is_empty() { list.remove(i); } else if let Some(x) = list.get_mut(i) { x.text = text; }
            return save(a, &list);
        }
        _ => return,
    }
    save(a, &list);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn it(t: &str, d: bool) -> Item { Item { text: t.into(), done: d } }

    #[test]
    fn encodes_both_ways() {
        let l = sample();
        assert_eq!(encode(&l), "1Renew car insurance\n0Send invoice to Bilal\n0Book flight for January");
        assert_eq!(decode(&encode(&l)), l);
    }
    #[test]
    fn any_text_survives() {
        // Digits in front, backslashes, quotes, equals signs, right-to-left text, emoji.
        let l = vec![it("0 apples", false), it("1st call", true), it("10", false), it(r"C:\path\n not a break", false), it("a=b \"q\"", true), it("دودھ خریدنا ہے", false), it("🎉 party", false)];
        assert_eq!(decode(&encode(&l)), l);
    }
    #[test]
    fn the_separator_cannot_get_into_a_task() {
        // A line break typed or pasted into a task becomes a space, so it can never split the task in two.
        let l = vec![it("one\ntwo", false), it("three\r\nfour", true)];
        let s = encode(&l);
        assert_eq!(s.matches('\n').count(), 1);
        assert_eq!(decode(&s), vec![it("one two", false), it("three four", true)]);
    }
    #[test]
    fn reads_anything() {
        assert_eq!(decode(""), vec![]);
        assert_eq!(decode("\n\n0\n1   \n"), vec![]);
        assert_eq!(decode("milk\n1eggs\nx"), vec![it("milk", false), it("eggs", true), it("x", false)]);
        assert_eq!(decode("é\n"), vec![it("é", false)]);
    }
    #[test]
    fn keeps_to_the_limits() {
        let many: String = (0..150).map(|i| format!("0task {i}\n")).collect();
        assert_eq!(decode(&many).len(), MAX_ITEMS);
        let long = it(&"ü".repeat(500), false);
        assert_eq!(decode(&encode(&[long]))[0].text.chars().count(), MAX_LEN);
        assert_eq!(clean("  a \t b  "), "a b");
    }
    #[test]
    fn hides_finished_tasks_first() {
        let l = vec![it("a", true), it("b", false), it("c", true), it("d", false), it("e", false)];
        assert_eq!(visible(&l, 9), vec![0, 1, 2, 3, 4]);
        assert_eq!(visible(&l, 3), vec![1, 3, 4]);
        assert_eq!(visible(&l, 4), vec![0, 1, 3, 4]);
        assert_eq!(visible(&l, 2), vec![1, 3]);
        assert_eq!(visible(&l, 0), Vec::<usize>::new());
        assert_eq!(visible(&[], 3), Vec::<usize>::new());
    }
    #[test]
    fn rows_grow_within_limits() {
        assert_eq!(rows(0, Size::M), 1);
        assert_eq!(rows(3, Size::M), 3);
        assert_eq!(rows(50, Size::M), ROWS_M);
        assert_eq!(rows(0, Size::L), 4);
        assert_eq!(rows(50, Size::L), ROWS_L);
        for k in 0..60 { assert!(rows(k, Size::L) >= rows(k, Size::M)); }
    }
}
