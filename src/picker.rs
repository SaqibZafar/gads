//! Two small pop-up windows the dock borrows when a drop-down menu is not enough: a list you can search,
//! and a box to type text in. Both block until the user finishes and return what was chosen or typed.
//!
//! Placeholder: `pick` falls back to a plain menu and `prompt` returns nothing until the real windows are written.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// One row of a searchable list: the text, a smaller line under it (may be empty), and whether it is the current choice.
#[derive(Clone, Default)]
pub struct Choice { pub label: String, pub hint: String, pub on: bool }

/// Shows a searchable list titled `title` near the pointer and returns the index of the chosen row.
pub fn pick(owner: HWND, title: &str, items: &[Choice]) -> Option<usize> {
    let _ = title;
    unsafe {
        let m = CreatePopupMenu().ok()?;
        for (i, c) in items.iter().enumerate().take(400) {
            let brk = if i > 0 && i % 32 == 0 { MF_MENUBARBREAK } else { MENU_ITEM_FLAGS(0) };
            let _ = AppendMenuW(m, brk | if c.on { MF_CHECKED } else { MF_STRING }, i + 1, &HSTRING::from(c.label.as_str()));
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(owner);
        let r = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, None, owner, None);
        let _ = DestroyMenu(m);
        (r.0 as usize).checked_sub(1)
    }
}
/// Asks for a line of text (or several lines when `multiline`), starting from `text`. None when cancelled.
pub fn prompt(owner: HWND, title: &str, text: &str, multiline: bool) -> Option<String> {
    let _ = (owner, title, text, multiline);
    None
}
