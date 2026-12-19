//! The typeface for each language: which ones are offered, and fetching one the PC does not have.
//!
//! Placeholder: offers the fonts that come with Windows until the real picker is written.
use crate::{sys, App};

/// Lets the user choose the typeface for the current language, and applies it.
pub fn choose(a: &mut App) {
    let cur = a.cfg.font();
    let items: Vec<_> = sys::FONT_NAMES.iter().enumerate().map(|(i, name)| (name.to_string(), sys::FONTS[i] == cur)).collect();
    if let Some(i) = a.popup(&items).checked_sub(1) { a.cfg.kv.insert(format!("font.{}", a.cfg.lang), sys::FONTS[i].into()); }
}
