//! topbar: the Waybar style's tiling (dwindle, as Hyprland lays windows out). Switched on and off with Ctrl+Alt+T or in
//! the bar settings; every open, resizable window of this desktop on the primary monitor gets a part of the work area,
//! the newest splitting the space of the one before it, with the style's gaps between them.

use super::*;

/// Tiling is on, for the keyboard hook's thread (Ctrl+Alt+F is only taken then).
pub(crate) static ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

thread_local! {
    static ORDER: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) }; // the tiled windows, oldest first
    static FLOAT: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) }; // left out of the tiling (Ctrl+Alt+F)
    static LAST: RefCell<(Vec<HWND>, Vec<(i32, i32, i32, i32)>)> = const { RefCell::new((Vec::new(), Vec::new())) }; // what was placed where
    static ON: Cell<u8> = const { Cell::new(0xFF) }; // 0 off, 1 on, 0xFF not read yet
}

/// The parts of `a` for `n` windows: each window but the last takes half of what is left, side by side while the rest
/// is wider than high, else one above the other; `gap` px between the parts.
pub(super) fn dwindle(a: RECT, n: usize, gap: i32) -> Vec<RECT> {
    let (mut out, mut r) = (Vec::with_capacity(n), a);
    for i in 0..n {
        if i + 1 == n {
            out.push(r);
            break;
        }
        if r.right - r.left >= r.bottom - r.top {
            let mid = r.left + (r.right - r.left) / 2;
            out.push(RECT { right: mid - gap / 2, ..r });
            r = RECT { left: mid + gap - gap / 2, ..r };
        } else {
            let mid = r.top + (r.bottom - r.top) / 2;
            out.push(RECT { bottom: mid - gap / 2, ..r });
            r = RECT { top: mid + gap - gap / 2, ..r };
        }
    }
    out
}

fn file() -> PathBuf {
    appdata_file("topbar-tiling.txt")
}

/// Tiling is on (and the bar is in the Waybar style: the other styles keep their windows as they are).
pub(crate) fn on() -> bool {
    if ON.get() == 0xFF {
        ON.set(std::fs::read_to_string(file()).is_ok_and(|s| s.trim() == "1") as u8);
    }
    ON.get() == 1 && rice()
}

pub(crate) fn set_on(on: bool) {
    ON.set(on as u8);
    let _ = std::fs::write(file(), if on { "1" } else { "0" });
    unsafe { retile(true) };
}

/// Ctrl+Alt+T in the Waybar style.
pub(super) fn toggle() {
    let _ = on(); // reads the file once
    set_on(ON.get() != 1);
}

/// Ctrl+Alt+F: the window in front leaves the tiling (floats) or comes back.
pub(super) unsafe fn toggle_float() {
    let w = GetForegroundWindow();
    FLOAT.with_borrow_mut(|f| if let Some(i) = f.iter().position(|&x| x == w) { f.remove(i); } else { f.push(w); });
    retile(true);
}

/// The windows to tile now: this desktop's open app windows on the primary monitor that can be resized, not floating,
/// not minimized; maximized ones only when `restore` (switching tiling on), else a maximized window stays over the rest.
unsafe fn tileable(restore: bool) -> Vec<HWND> {
    let primary = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
    FLOAT.with_borrow_mut(|f| f.retain(|&w| IsWindow(w) != 0));
    // shortcut: the primary monitor only, a bar on another monitor leaves its windows alone; upgrade with per-monitor orders
    BTNS.with_borrow(|b| b.iter().flat_map(|b| b.wins.iter().copied()).collect::<Vec<_>>()).into_iter()
        .filter(|&w| IsIconic(w) == 0 && (restore || IsZoomed(w) == 0))
        .filter(|&w| GetWindowLongW(w, GWL_STYLE) as u32 & WS_THICKFRAME != 0 && MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST) == primary)
        .filter(|w| !FLOAT.with_borrow(|f| f.contains(w)))
        .collect()
}

/// Lays the windows out again when the set of windows changed, or always with `force`.
pub(super) unsafe fn retile(force: bool) {
    ACTIVE.store(on(), Relaxed);
    if !on() {
        LAST.with_borrow_mut(|l| *l = (Vec::new(), Vec::new()));
        return;
    }
    let now = tileable(force);
    let order = ORDER.with_borrow_mut(|o| {
        o.retain(|w| now.contains(w));
        o.extend(now.iter().filter(|w| !o.contains(w)).copied().collect::<Vec<_>>());
        o.clone()
    });
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY), &mut mi);
    let parts: Vec<(i32, i32, i32, i32)> = dwindle(mi.rcWork, order.len(), sc(8)).iter().map(|r| (r.left, r.top, r.right, r.bottom)).collect();
    if !force && LAST.with_borrow(|l| l.0 == order && l.1 == parts) {
        return;
    }
    for (&w, &(left, top, right, bottom)) in order.iter().zip(&parts) {
        if IsZoomed(w) != 0 {
            ShowWindow(w, SW_RESTORE);
        }
        place_frame(w, RECT { left, top, right, bottom });
    }
    LAST.with_borrow_mut(|l| *l = (order, parts));
}

/// A tiled window `w` was dragged and let go: dropped on another tiled window they swap places, anywhere else it goes
/// back to its own. False when `w` is not tiled (the edge snap takes it then).
pub(super) unsafe fn dropped(w: HWND) -> bool {
    if !on() || !ORDER.with_borrow(|o| o.contains(&w)) {
        return false;
    }
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let under = LAST.with_borrow(|(wins, parts)| {
        wins.iter().zip(parts).find(|&(&x, &(l, t, r, b))| x != w && pt.x >= l && pt.x < r && pt.y >= t && pt.y < b).map(|(&x, _)| x)
    });
    if let Some(other) = under {
        ORDER.with_borrow_mut(|o| {
            let (i, j) = (o.iter().position(|&x| x == w), o.iter().position(|&x| x == other));
            if let (Some(i), Some(j)) = (i, j) {
                o.swap(i, j);
            }
        });
    }
    retile(true);
    true
}

/// A tiled window is being dragged: the edge snap's preview stays off for it.
pub(super) fn is_tiled(w: HWND) -> bool {
    on() && ORDER.with_borrow(|o| o.contains(&w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dwindle_halves_what_is_left_along_its_longer_side() {
        let a = RECT { left: 0, top: 0, right: 1000, bottom: 600 };
        let parts = |n| dwindle(a, n, 10).iter().map(|r| (r.left, r.top, r.right, r.bottom)).collect::<Vec<_>>();
        assert!(parts(0).is_empty());
        assert_eq!(parts(1), [(0, 0, 1000, 600)]);
        assert_eq!(parts(2), [(0, 0, 495, 600), (505, 0, 1000, 600)]);
        // the right half (495 x 600) is higher than wide: the third window goes under the second
        assert_eq!(parts(3), [(0, 0, 495, 600), (505, 0, 1000, 295), (505, 305, 1000, 600)]);
        assert_eq!(parts(4), [(0, 0, 495, 600), (505, 0, 1000, 295), (505, 305, 747, 600), (757, 305, 1000, 600)]);
    }
}
