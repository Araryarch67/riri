//! topbar: snapping, sticking and tiling windows.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;

pub(super) static STICK: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0xFF); // 0 off, 1 on, 0xFF not read yet
thread_local! {
    pub(super) static DRAG_SIZE: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
}

/// Where a window dropped with the pointer at `pt` goes.
#[derive(Clone, Copy)]
pub(super) enum Snap {
    Max,
    Half(RECT), // a half or a quarter
}

/// The top edge maximizes, the left / right edge takes that half of the work area and its corners (the last `zone` px
/// of an edge) that quarter, with `gap` px between the parts; None away from the edges. The edges are the work area's:
/// while a window is dragged Windows keeps the pointer in it, so with the gaps' appbars it never reaches the screen's.
pub(super) fn snap_target(pt: POINT, a: RECT, gap: i32, zone: i32) -> Option<Snap> {
    let (mx, my) = (a.left + (a.right - a.left) / 2, a.top + (a.bottom - a.top) / 2);
    let (left, right) = (RECT { right: mx - gap / 2, ..a }, RECT { left: mx + gap - gap / 2, ..a });
    let (at_l, at_r, at_t, at_b) = (pt.x <= a.left + 1, pt.x >= a.right - 2, pt.y <= a.top + 1, pt.y >= a.bottom - 2);
    let (near_l, near_r, near_t, near_b) = (pt.x <= a.left + zone, pt.x >= a.right - 1 - zone, pt.y <= a.top + zone, pt.y >= a.bottom - 1 - zone);
    let top = |r: RECT| RECT { bottom: my - gap / 2, ..r };
    let bottom = |r: RECT| RECT { top: my + gap - gap / 2, ..r };
    let side = if (at_l && near_t) || (at_t && near_l) {
        top(left)
    } else if (at_r && near_t) || (at_t && near_r) {
        top(right)
    } else if (at_l && near_b) || (at_b && near_l) {
        bottom(left)
    } else if (at_r && near_b) || (at_b && near_r) {
        bottom(right)
    } else if at_t {
        return Some(Snap::Max);
    } else if at_l {
        left
    } else if at_r {
        right
    } else {
        return None;
    };
    Some(Snap::Half(side))
}

/// The snap a moved (not resized) window `w` would get if dropped now, with the work area it lands in. None where
/// Explorer snaps by itself and offers the other windows (Snap Assist): a resize after it undid both. Not in the status
/// bar's style, whose gaps are appbars on the edges (gap_bars): Windows does not snap against those.
unsafe fn drop_target(w: HWND) -> Option<(Snap, RECT)> {
    if (!rice() && !find_other("Shell_TrayWnd").is_null()) || IsWindowVisible(w) == 0 || IsZoomed(w) != 0 || crate::tiling::is_tiled(w) {
        return None;
    }
    if GetWindowLongW(w, GWL_STYLE) as u32 & WS_THICKFRAME == 0 {
        return None;
    }
    let r = frame(w);
    let size = (r.right - r.left, r.bottom - r.top);
    if DRAG_SIZE.get() == (0, 0) {
        DRAG_SIZE.set(size); // dragged out of maximized: its size once Windows restored it
    }
    if DRAG_SIZE.get() != size {
        return None; // a resize, not a move
    }
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
        return None;
    }
    let gap = if rice() { sc(8) } else { 0 };
    snap_target(pt, mi.rcWork, gap, sc(48)).map(|s| (s, mi.rcWork))
}

thread_local! {
    static PREVIEW: Cell<(HWND, usize, HWND)> = const { Cell::new((null_mut(), 0, null_mut())) }; // (overlay, timer, dragged window)
}

/// The see-through accent area under a dragged window that shows where it snaps on release, as Windows draws it.
unsafe fn preview_window() -> HWND {
    let (ov, t, w) = PREVIEW.get();
    if !ov.is_null() {
        return ov;
    }
    let class = wide("topbar_snapview");
    let hi = GetModuleHandleW(null());
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: hi, hbrBackground: CreateSolidBrush(pal().accent), lpszClassName: class.as_ptr(), ..zeroed() });
    let ov = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hi, null());
    SetLayeredWindowAttributes(ov, 0, 80, LWA_ALPHA);
    let round: u32 = 2; // DWMWCP_ROUND
    DwmSetWindowAttribute(ov, 33, &round as *const _ as *const _, 4); // DWMWA_WINDOW_CORNER_PREFERENCE (Windows 11)
    PREVIEW.set((ov, t, w));
    ov
}

unsafe extern "system" fn preview_tick(_: HWND, _: u32, _: usize, _: u32) {
    let (ov, _, w) = PREVIEW.get();
    match drop_target(w) {
        Some((s, a)) => {
            let r = match s { Snap::Max => a, Snap::Half(r) => r };
            SetWindowPos(ov, w, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_SHOWWINDOW); // right under the window
        }
        None => {
            ShowWindow(ov, SW_HIDE);
        }
    }
}

/// A drag starts (`w`) or ends (null): the preview follows the pointer while it lasts.
unsafe fn preview_drag(w: HWND) {
    let (ov, t, _) = PREVIEW.get();
    if t != 0 {
        KillTimer(null_mut(), t);
    }
    if !ov.is_null() {
        ShowWindow(ov, SW_HIDE);
    }
    if w.is_null() {
        PREVIEW.set((ov, 0, null_mut()));
        return;
    }
    let ov = preview_window();
    PREVIEW.set((ov, SetTimer(null_mut(), 0, 30, Some(preview_tick)), w));
}

/// Moves `w` so that its visible frame (without the invisible resize borders) fills `r`.
pub(super) unsafe fn place_frame(w: HWND, r: RECT) {
    let (mut wr, fr) = (zeroed::<RECT>(), frame(w));
    GetWindowRect(w, &mut wr);
    let (dl, dt, dr, db) = (fr.left - wr.left, fr.top - wr.top, wr.right - fr.right, wr.bottom - fr.bottom);
    SetWindowPos(w, null_mut(), r.left - dl, r.top - dt, r.right - r.left + dl + dr, r.bottom - r.top + dt + db, SWP_NOZORDER | SWP_NOACTIVATE);
}

/// A window dropped with the pointer on the screen edge snaps (Windows 11 style): left / right edge = that half of the monitor's
/// work area, top edge = maximized, with a preview while it is dragged. Only resizable windows, only where Windows does
/// not do it (drop_target).
pub(super) unsafe extern "system" fn snap_proc(_: windows_sys::Win32::UI::Accessibility::HWINEVENTHOOK, ev: u32, w: HWND, id: i32, _: i32, _: u32, _: u32) {
    if id != 0 || w.is_null() {
        return;
    }
    drag_watch(ev == 0x000A);
    if ev == 0x000A {
        // the drag starts: its size, so that the end can tell a move (magnet) from a resize (left alone)
        // a maximized window is restored as the drag moves it: its size is read then (drop_target)
        let r = frame(w);
        DRAG_SIZE.set(if IsZoomed(w) != 0 { (0, 0) } else { (r.right - r.left, r.bottom - r.top) });
        preview_drag(w);
        return;
    }
    preview_drag(null_mut());
    if IsWindowVisible(w) == 0 || IsZoomed(w) != 0 {
        return;
    }
    if crate::tiling::dropped(w) {
        return; // a tiled window: swapped with the one it was dropped on, or back in its place
    }
    if stick() && !edge_snap(w) {
        let r = frame(w);
        if DRAG_SIZE.get() == (r.right - r.left, r.bottom - r.top) {
            magnet_window(w, r);
        }
        return;
    }
    match drop_target(w) {
        Some((Snap::Max, _)) => {
            ShowWindow(w, SW_MAXIMIZE);
        }
        Some((Snap::Half(r), _)) => place_frame(w, r),
        None => {}
    }
}

pub(super) fn stick_file() -> PathBuf {
    appdata_file("topbar-stick.txt")
}

pub(crate) fn stick() -> bool {
    if STICK.load(Relaxed) == 0xFF {
        STICK.store(std::fs::read_to_string(stick_file()).is_ok_and(|s| s.trim() == "1") as u8, Relaxed);
    }
    STICK.load(Relaxed) == 1
}

pub(crate) fn set_stick(on: bool) {
    STICK.store(on as u8, Relaxed);
    let _ = std::fs::write(stick_file(), if on { "1" } else { "0" });
}

/// Would the edge snap above take this drop (the pointer on a screen edge)?
pub(super) unsafe fn edge_snap(w: HWND) -> bool {
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut mi) != 0
        && GetWindowLongW(w, GWL_STYLE) as u32 & WS_THICKFRAME != 0
        && snap_target(pt, mi.rcWork, 0, sc(48)).is_some()
}

/// The window's visible frame (without the invisible resize borders Windows 10/11 add around it).
pub(super) unsafe fn frame(w: HWND) -> RECT {
    let mut r: RECT = zeroed();
    if DwmGetWindowAttribute(w, 9, &mut r as *mut _ as *mut _, size_of::<RECT>() as u32) != 0 {
        GetWindowRect(w, &mut r); // DWMWA_EXTENDED_FRAME_BOUNDS failed
    }
    r
}

/// How far to move `r` so that its nearest edge within `d` px lands on one of the edges (0 when none is that close).
/// `xs`/`ys`: the vertical / horizontal lines it may stick to.
pub(super) fn magnet(r: RECT, xs: &[i32], ys: &[i32], d: i32) -> (i32, i32) {
    let best = |a: i32, b: i32, es: &[i32]| es.iter().flat_map(|&e| [e - a, e - b]).filter(|v| v.abs() <= d).min_by_key(|v| v.abs()).unwrap_or(0);
    (best(r.left, r.right, xs), best(r.top, r.bottom, ys))
}

pub(super) unsafe fn magnet_window(w: HWND, r: RECT) {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
        return;
    }
    let a = mi.rcWork;
    let (mut xs, mut ys) = (vec![a.left, a.right], vec![a.top, a.bottom]);
    // the other windows' edges: only those beside this one (overlapping along the other axis), so a far window does not pull
    let mut v: Vec<HWND> = Vec::new();
    EnumWindows(Some(collect), &mut v as *mut _ as LPARAM);
    for o in v.into_iter().filter(|&o| o != w && IsIconic(o) == 0 && IsZoomed(o) == 0) {
        let f = frame(o);
        if f.top < r.bottom && f.bottom > r.top {
            xs.extend([f.left, f.right]);
        }
        if f.left < r.right && f.right > r.left {
            ys.extend([f.top, f.bottom]);
        }
    }
    let (dx, dy) = magnet(r, &xs, &ys, sc(14));
    if (dx, dy) != (0, 0) {
        let mut wr: RECT = zeroed();
        GetWindowRect(w, &mut wr);
        SetWindowPos(w, null_mut(), wr.left + dx, wr.top + dy, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// Win+1..9: opens the n-th app button's pin, or brings its window up (a second press on the only window minimizes it,
/// with several windows each press moves on to the next one).
pub(super) unsafe fn win_num(n: usize) {
    let Some((wins, pin)) = BTNS.with_borrow(|b| b.get(n + 1).map(|b| (b.wins.clone(), b.pin))) else { return };
    if wins.is_empty() {
        if let Some(l) = pin.and_then(|p| PINS.with_borrow(|p2| p2.get(p).map(|x| x.lnk.clone()))) {
            open(&l);
        }
        return;
    }
    let i = wins.iter().position(|&w| w == GetForegroundWindow());
    let w = i.map_or(wins[0], |i| wins[(i + 1) % wins.len()]);
    if wins.len() == 1 && i.is_some() {
        note_minimize(w);
        ShowWindow(w, SW_MINIMIZE);
    } else {
        bring(w);
    }
}

/// Puts the open, not minimized windows side by side in the work area.
pub(super) unsafe fn tile_windows() {
    let wins: Vec<HWND> = BTNS.with_borrow(|b| b.iter().flat_map(|b| b.wins.iter().copied()).filter(|&w| IsIconic(w) == 0).collect());
    if wins.is_empty() {
        return;
    }
    let mut wa: RECT = zeroed();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut _ as *mut _, 0);
    for &w in &wins {
        ShowWindow(w, SW_RESTORE); // a maximized window ignores tiling
    }
    TileWindows(null_mut(), MDITILE_VERTICAL, &wa, wins.len() as u32, wins.as_ptr());
}

/// The end of what was typed (the pill is narrow), with a caret.
pub(super) fn pill_text(q: &str) -> String {
    let skip = q.chars().count().saturating_sub(16);
    format!("{}|", q.chars().skip(skip).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_targets_keep_the_gap_between_the_parts() {
        let a = RECT { left: 12, top: 66, right: 2548, bottom: 1588 };
        // the target as (left, top, right, bottom), (0, 0, 0, 0) for maximized; the pointer stays inside the work area
        let at = |x, y| snap_target(POINT { x, y }, a, 12, 48).map(|s| match s { Snap::Max => (0, 0, 0, 0), Snap::Half(r) => (r.left, r.top, r.right, r.bottom) });
        assert_eq!(at(1280, 66), Some((0, 0, 0, 0)));
        assert_eq!(at(12, 800), Some((12, 66, 1274, 1588)));
        assert_eq!(at(2547, 800), Some((1286, 66, 2548, 1588)));
        // the corners: quarters, from the side edge near the top / bottom or from the top edge near a side
        assert_eq!(at(12, 80), Some((12, 66, 1274, 821)));
        assert_eq!(at(2530, 66), Some((1286, 66, 2548, 821)));
        assert_eq!(at(2547, 1587), Some((1286, 833, 2548, 1588)));
        assert_eq!(at(12, 1560), Some((12, 833, 1274, 1588)));
        assert_eq!(at(1280, 800), None);
    }
}
