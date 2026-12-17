//! topbar: a coloured border round every app window in the Waybar style, drawn by DWM (Windows 11): the accent on the
//! window in front, a quiet grey on the others, and square corners. Windows 10 has neither and ignores the calls.
use super::*;

const DWMWA_BORDER_COLOR: u32 = 34;
const DEFAULT: u32 = 0xFFFF_FFFF; // DWMWA_COLOR_DEFAULT: Windows' own border again
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;

thread_local! {
    static SET: RefCell<Vec<(HWND, u32)>> = const { RefCell::new(Vec::new()) }; // what each window was given
}

unsafe fn put(w: HWND, c: u32) {
    DwmSetWindowAttribute(w, DWMWA_BORDER_COLOR, &c as *const u32 as _, 4);
    let corner: u32 = if c == DEFAULT { 0 } else { 1 }; // DWMWCP_DEFAULT / DWMWCP_DONOTROUND
    DwmSetWindowAttribute(w, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const u32 as _, 4);
}

/// Colours the open windows' borders (on window events and the 5 s safety net); only changes go to DWM.
pub(super) unsafe fn update() {
    let fg = GetForegroundWindow();
    let wins: Vec<HWND> = if rice() { BTNS.with_borrow(|b| b.iter().flat_map(|b| b.wins.iter().copied()).collect()) } else { Vec::new() };
    let (front, rest) = (pal().accent, mix(pal().bg, pal().text, 0.25));
    SET.with_borrow_mut(|set| {
        set.retain(|&(w, _)| {
            let alive = IsWindow(w) != 0;
            if alive && !wins.contains(&w) {
                put(w, DEFAULT); // the style changed: Windows' border again
            }
            alive && wins.contains(&w)
        });
        for w in wins {
            let c = if w == fg { front } else { rest };
            match set.iter_mut().find(|x| x.0 == w) {
                Some(x) if x.1 == c => {}
                Some(x) => {
                    x.1 = c;
                    put(w, c);
                }
                None => {
                    set.push((w, c));
                    put(w, c);
                }
            }
        }
    });
}

/// The bar closes: every window gets Windows' own border back.
pub(super) unsafe fn clear() {
    SET.take().into_iter().filter(|&(w, _)| IsWindow(w) != 0).for_each(|(w, _)| put(w, DEFAULT));
}
