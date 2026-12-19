//! Network: speed down and up, a minute of history, and the PC's addresses.
use super::*;

#[derive(Default)]
pub struct State {}
use crate::ui::{bytes, rate};

pub static SPEC: Spec = Spec { id: "net", name: "Network", height, paint, click: no_click, tick: no_tick, data: no_data, settings: no_settings, animated: still };

fn height(_: &App, size: Size, _w: f32) -> f32 { match size { Size::S => 62.0, Size::M => 94.0, Size::L => 180.0 } }
/// The chart's top: the fastest moment in the history, never below 32 KB/s so a quiet line stays flat.
pub fn scale<'a>(h: impl IntoIterator<Item = &'a f32>) -> f32 { h.into_iter().cloned().filter(|q| q.is_finite()).fold(32768.0, f32::max) }
fn paint(a: &mut App, r: R, size: Size) {
    a.card(r);
    let (ink, ink2, dim, accent, teal, amber, track) = (a.th.ink, a.th.ink2, a.th.dim, a.th.accent, a.th.teal, a.th.amber, a.th.track);
    let (dn, up, sess, ip) = (a.d.down, a.d.up, a.d.sess, a.d.ip.clone());
    let max = scale(a.d.dh.iter().chain(&a.d.uh));
    if size == Size::S {
        // Both rates on the leading side, a small chart of both on the trailing side.
        let x = r.x + 10.0;
        let (cw, cx) = (44.0, r.x + r.w - 54.0);
        a.g.text(t("Network"), x, r.y + 7.0, r.w - 20.0, 16.0, META, 400, ink2, Al::L);
        if !a.d.online {
            a.g.text(t("No connection"), x, r.y + 27.0, r.w - 20.0, 18.0, META, 600, amber, Al::L);
            return;
        }
        for (i, (c, col, q)) in [('\u{E74B}', accent, dn), ('\u{E74A}', teal, up)].into_iter().enumerate() {
            let ry = r.y + 23.0 + i as f32 * 17.0;
            a.g.icon(c, x - 1.0, ry, 12.0, 17.0, 9.5, col);
            a.g.text(&n(&rate(q)), x + 15.0, ry, cx - x - 19.0, 17.0, BODY, 600, ink, Al::L);
        }
        a.spark(&a.d.uh, cx, r.y + 47.0, cw, 30.0, max, teal, true);
        a.spark(&a.d.dh, cx, r.y + 47.0, cw, 30.0, max, accent, true);
        return;
    }
    let (ix, iw, y) = (r.x + 12.0, r.w - 24.0, r.y);
    let big = size == Size::L;
    a.g.text(t("Network"), ix, y + 8.0, 90.0, 16.0, BODY, 600, ink, Al::L);
    if !a.d.online { a.g.text(t("No connection"), ix + 100.0, y + 8.0, iw - 100.0, 16.0, META, 600, amber, Al::R); }
    else if big { a.g.text(t("This session"), ix + 100.0, y + 8.0, iw - 100.0, 16.0, META, 400, ink2, Al::R); }
    else { a.g.text(&n(&tf("{0} down, {1} up", &[&bytes(sess.0), &bytes(sess.1)])), ix + 80.0, y + 8.0, iw - 80.0, 16.0, META, 400, ink2, Al::R); }
    for (i, (c, col, q)) in [('\u{E74B}', accent, dn), ('\u{E74A}', teal, up)].into_iter().enumerate() {
        let ry = y + 27.0 + i as f32 * 20.0;
        a.g.icon(c, ix - 1.0, ry, 14.0, 20.0, 11.0, col);
        a.g.text(&n(&rate(q)), ix + 18.0, ry, 80.0, 20.0, VALUE, 600, ink, Al::L);
    }
    let bottom = if big {
        // Large: the session's totals beside the rates, then a taller chart across the card, down above the line and
        // up below it, with the scale's top written in its corner.
        for (i, s) in [tf("{0} down", &[&bytes(sess.0)]), tf("{0} up", &[&bytes(sess.1)])].iter().enumerate() {
            a.g.text(&n(s), ix + 110.0, y + 27.0 + i as f32 * 20.0, iw - 110.0, 20.0, BODY, 600, ink, Al::R);
        }
        let b = y + 117.0;
        a.spark(&a.d.dh, ix, b, iw, 36.0, max, accent, true);
        a.spark(&a.d.uh, ix, b, iw, 36.0, max, teal, false);
        a.g.fill(ix, b - 0.5, iw, 1.0, 0.0, track);
        a.g.text(&n(&rate(max)), ix, y + 67.0, iw, 14.0, 10.5, 400, dim, Al::R);
        y + r.h - 24.0
    } else {
        let (cx, cw, b) = (ix + 104.0, iw - 104.0, y + 47.0);
        a.spark(&a.d.dh, cx, b, cw, 18.0, max, accent, true);
        a.spark(&a.d.uh, cx, b, cw, 18.0, max, teal, false);
        a.g.fill(cx, b - 0.5, cw, 1.0, 0.0, track);
        y + 70.0
    };
    a.g.text(&ip, ix, bottom, 130.0, 16.0, META, 400, ink2, Al::L);
    let label = match (&a.public_ip, a.ip_busy) { (_, true) => t("Looking up\u{2026}").to_string(), (Some(s), _) => s.clone(), _ => t("Show public IP").to_string() };
    let tw = a.g.width(&label, META, 600);
    let hot = a.zone(ix + iw - tw - 6.0, bottom - 3.0, tw + 10.0, 22.0, Act::PublicIp);
    let link = a.th.link;
    a.g.text(&label, ix + 120.0, bottom, iw - 120.0, 16.0, META, 600, if hot { ink } else { link }, Al::R);
}

#[cfg(test)]
mod tests {
    #[test]
    fn chart_scale() {
        assert_eq!(super::scale(&[]), 32768.0);
        assert_eq!(super::scale(&[1000.0, 50000.0, f32::INFINITY, f32::NAN]), 50000.0);
    }
}
