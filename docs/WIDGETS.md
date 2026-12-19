# Writing a widget

Sidebar Dock draws everything itself with Direct2D. There is no HTML and no UI toolkit. A widget is one Rust file in
`src/widgets/` that draws into a box it is given. This page is everything you need to write one.

## The shape of a widget

```rust
//! Weather: now, and the days ahead.
use super::*;                       // Spec, Size, R, App, Act, t, tf, n, Al, Argb, alpha, mix, v, BODY, META, VALUE, TITLE, FIGURE, GAP

#[derive(Default)]
pub struct State { /* what the widget remembers while the dock runs */ }

pub static SPEC: Spec = Spec { id: "weather", name: "Weather", height, paint, click, tick, data, settings, animated };
const KIND: usize = WEATHER;        // this widget's number, from widgets/mod.rs

fn height(a: &App, size: Size, w: f32) -> f32 { match size { Size::S => 62.0, Size::M => 70.0, Size::L => 214.0 } }
fn paint(a: &mut App, r: R, size: Size) { a.card(r); /* draw inside r */ }
fn click(a: &mut App, code: u32) {}                                   // a zone made with a.wz(KIND, code, ..) was clicked
fn tick(a: &mut App) {}                                               // once a second while the widget is on the dock
fn data(a: &mut App, tag: u32, r: Result<Vec<u8>, String>) {}         // the reply to a.fetch(KIND, tag, url)
fn settings(a: &mut App, y: f32) -> f32 { 0.0 }                       // draw settings card(s) from y; return height used
fn animated(a: &App) -> bool { false }                                // true while something on the card is moving
```

Use `no_click`, `no_tick`, `no_data`, `no_settings`, `still` from `mod.rs` for the functions you don't need.
Your state is `a.ws.<your module>` (already declared in `widgets::States`). The widget is already registered in
`KINDS`; **do not edit `mod.rs` or any file other than your own** unless your task says so.

Borrowing: `a.ws.weather` and `a.g` are different fields, so you can read one while drawing with the other. You
cannot hold a borrow of `a.ws.weather` across a call to a method on `a` (`a.card`, `a.zone`, `a.hm`); copy what you
need into locals first, as the existing widgets do.

## Sizes and geometry

All coordinates are dock units: 1 unit is 1 pixel at 100% scaling. Never read the screen or the DPI.

| Size | Width | Height | What it shows |
|---|---|---|---|
| `Size::S` | 149 (one column) | **62 for every widget**, so small tiles line up | the essentials only |
| `Size::M` | 304 (two columns) | yours to choose | the normal card |
| `Size::L` | 304 | yours to choose, taller than M | more detail |

On a one-column bar every widget is drawn at `Size::S`. `r.w` is always 149 or 304 today, but draw relative to
`r.x`/`r.w` anyway. Inside an M or L card, content starts 12 in from each side and titles sit at `r.y + 8`; inside an
S tile the inset is 10. Cards are 6 apart; that is the grid's job, not yours.

Type sizes (one family, set by the user): `META` 11.5 for secondary lines, `BODY` 12.5 for titles (weight 600) and
text, `VALUE` 14, `TITLE` 18 for a card's headline, `FIGURE` 29 for one big number. Weights: 400 and 600 only.

## Drawing

`a.card(r)` draws the card background for the current theme and style; call it first. For a card with its own
coloured background (the prayer and weather cards) use `a.sky_card(r, top, bottom)`; text on those is white
(`0xFFF3F6F9`, secondary `0xDDFFFFFF`).

Everything else is on `a.g` (`src/gfx.rs`):

- `text(s, x, y, w, h, size, weight, colour, Al::L | Al::C | Al::R)`: one line, vertically centred in the box, cut with "…" when too long.
- `para(s, x, y, w, h, size, weight, colour)`: wrapped lines from the top of the box.
- `width(s, size, weight) -> f32`: how wide a string is.
- `icon(code, x, y, w, h, size, colour)`: a glyph from Segoe Fluent Icons, such as `'\u{E768}'` (play), `'\u{E769}'` (pause), `'\u{E73E}'` (tick), `'\u{E710}'` (plus), `'\u{E711}'` (close), `'\u{E70D}'` (chevron down).
- `fill(x, y, w, h, radius, colour)`, `stroke(x, y, w, h, radius, colour, thickness)`, `grad(x, y, w, h, radius, top, bottom, horizontal)`.
- `dot(cx, cy, r, colour)`, `oval(cx, cy, rx, ry, colour)`, `glow(cx, cy, r, colour)` (fades to nothing at r), `ring(cx, cy, r, thickness, percent, track, colour)`.
- `line(&[v(x, y), ..], colour, thickness, None)`: a rounded polyline; `Some(base_y)` also fills down to that y with a faint tint.
- `poly(&[v(x, y), ..], colour)`: a filled shape.
- `clip(x, y, w, h)` / `unclip()`: must be paired.
- `a.spark(&hist, x, base, w, h, max, colour, up)`: a small history chart. `a.tip(text, cx, bottom, r)`: a small label above a point.

Colours are `0xAARRGGBB`. `alpha(c, 0.5)` fades one; `mix(a, b, 0.3)` blends two.

## Colours come from the theme

The dock has dark, light and high-contrast themes and cards, flat and minimal styles. **Never write a colour
literal for text, controls or data** (the exception is white text on a sky card and the pictures you draw there).
Take them from `a.th` (`ui::Theme`):

| Token | Use |
|---|---|
| `ink`, `ink2`, `dim` | main text, secondary text, faintest text |
| `accent`, `link`, `on_accent` | the user's accent, link-coloured text, text on an accent fill |
| `track` | the empty part of a bar or ring |
| `amber` | **only** for hot, nearly full, or needs attention |
| `teal`, `violet`, `red` | second and third data series; `red` for a loss or an error |
| `field`, `hover` | a small control at rest and under the pointer |
| `well`, `sel` | the trough of a segmented control and its selected part |
| `pill`, `pill_ink` | the highlight on a sky card and the text on it |
| `light`, `hc`, `flat`, `minimal` | which theme and style is on, when a drawing has to differ |

Buttons on a card are outlines or `field` fills, never accent fills: nothing on a bar you only glance at should
shout. In high contrast (`a.th.hc`) draw no scenery, only the data.

## Text: every string goes through `t`

The dock ships in 16 languages. English is the key:

```rust
t("Weather")                                   // the string in the current language
tf("{0} in {1}", &[name, &span])               // with values; a translation may reorder {0} and {1}
n("5:05")                                      // digits in the language's own numerals (Arabic, Persian)
a.hm(minutes) / a.hm_full(minutes)             // a time of day in the user's clock style, already localised
```

- Wrap **every** user-visible string in `t(..)` or `tf(..)`, and every number you show in `n(..)`.
- Pass string literals to `t`/`tf`: `tools/strings.py` collects them for the translators by reading the source.
- Do not build sentences by joining pieces; use one `tf` template so word order can change.
- Do not edit `src/lang/*.rs`; the translators fill them in afterwards.

## Right to left

In Arabic, Persian and Urdu the whole dock is mirrored for you: `a.g` flips every x, and text aligns to the other
side. So draw as if left to right and `Al::L` means "the side text starts on". Two things to know:

- A picture or chart that must **not** flip (a clock face, a compass, the sun's path, a weather drawing) goes
  between `let k = a.g.ltr(x, w);` and `a.g.unltr(k);`, where `x, w` is the box it occupies. It moves to the
  mirrored place but keeps its shape.
- Clickable zones: always make them with `a.zone(..)` or `a.wz(..)` using the same coordinates you draw with.

## Clicks

`a.wz(KIND, code, x, y, w, h) -> bool` makes a box clickable and returns true while the pointer is on it (use it to
draw the hover state). A click calls your `click(a, code)`. After `click` returns the dock saves settings and
redraws. For choices use `a.popup(&[(label, ticked), ..]) -> usize` (a plain menu; returns the row from 1, 0 if
dismissed), `a.pick(title, &[picker::Choice { label, hint, on }, ..]) -> Option<usize>` (a searchable list) and
`a.prompt(title, text, multiline) -> Option<String>` (a box to type in). `crate::open_url(url)` opens the browser.

## Settings

Keep your settings as text under keys that start with your id: `a.kv("weather.source")`,
`a.set_kv("weather.source", "met")`, `a.del_kv(..)`. They are saved in the user's settings file and survive a
reinstall. Never store a secret anywhere else.

To give the user controls, implement `settings(a, y) -> f32`: draw one card at `y` and return its height plus `GAP`.
The settings page is 320 wide; content runs from `ui::IX` for `ui::IW`. Rows are 31 apart, starting at `y + 29`:

```rust
fn settings(a: &mut App, y: f32) -> f32 {
    let h = 30.0 + 31.0 * 2.0 + 8.0;
    a.s_card(y, h);
    a.s_title(t("Weather"), y);
    a.s_pick(t("Source"), t("Open-Meteo"), y + 29.0, Act::W(KIND, 100));   // label, current value, opens a list
    a.s_toggle(t("Fahrenheit"), on, y + 60.0, Act::W(KIND, 101));          // a switch
    h + GAP
}
```

Also available: `a.s_seg(y, &[(label, act, selected), ..])`, `a.s_button(label, x, y, w, act, primary)`,
`a.s_chip(label, on, live, x, y, w, act)`.

## Going online

Only do it for a widget whose purpose needs it, and only while the widget is on the dock.

```rust
a.fetch(KIND, 1, &url);                                  // returns at once; the reply arrives in data(a, 1, result)
a.fetch_with(KIND, 1, &url, &[("X-Key", key)], agent);   // with request headers
```

- Replies are parsed with `crate::json::J` (`J::parse(text)?.get("a").at(0).num()`); a reply can be anything, so
  never index or unwrap it: every lookup returns an Option.
- Keep the last good data and show it with its age when a refresh fails. Show one short line when there is nothing
  yet ("No connection", "Add a key in settings").
- Refresh rarely (weather every 30 minutes, markets every 5) and never more often than the service allows. Count
  seconds in `tick`.
- Send as little as possible. A location goes out rounded to two decimals at most.
- `crate::net::encode(s)` makes text safe inside an address.
- `a.demo` is true when the dock is rendering a screenshot: **show built-in sample data and fetch nothing**.

## Animation

`a.anim` is seconds since the dock started. If something on your card moves, return true from `animated` (only
while it is really moving and only if `a.cfg.anim` is on) and derive positions from `a.anim`. The dock then redraws
about 15 times a second, which costs processor time on a tool that is meant to cost none, so: one small moving
thing per card, slow, confined to a small area, and nothing moving when `a.cfg.anim` is off.

## Checking your work

```
cargo check                    # must be free of errors, and of warnings in your file
cargo test                     # add tests for anything you calculate or parse
cargo build --release
python -I tools/shot.py out.png "layout=weather:m,weather:s,cpu:s" --h 400
```

`tools/shot.py` renders the dock to a PNG with sample data and no window; open the PNG and look at it. Lines after
the file name are settings: `layout=id:size,..` (sizes `s`, `m`, `l`), `cols=1..4`, `theme=0|1|3` (dark, light,
high contrast), `style=0|1|2` (cards, flat, minimal), `lang=ur`, `kv.weather.source=met`. `--min 1290` sets the time
of day in minutes; `--settings` shows the settings page.

Look at every size in dark and light, at `lang=ur` (right to left), and at `cols=1`. Text must not overflow its card,
touch its edges, or collide with a drawing. Compare with the mockups in `design/0.8/`.

## Rules

- No new crates. The program is one small file and stays that way; use the `windows` crate that is already there.
- Nothing may panic on bad input: no `unwrap` on data from a file, the network or the system.
- Comments say why, in plain words. Match the style of the file you are in.
- The program never sends anything about the user anywhere, beyond what a widget's own service needs to answer.
