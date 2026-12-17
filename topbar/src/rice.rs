//! topbar: the Waybar style's status bar. A thin solid strip instead of a taskbar: Start, the virtual desktops (Pac-Man)
//! and the open apps on the left; the tray, the language and the battery on the right, then the readings (disk, processor,
//! memory, network speed, volume, network, time) as coloured pills with Nerd Font icons, the gear and power. The cells keep the ids of the
//! taskbar's elements (an app's button index, CLOCK, VOL_I, TAPP + n ...), so clicks, menus, tooltips and the panels they
//! open work as on the normal bar.
use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_D, VK_LEFT, VK_LWIN, VK_RIGHT};

/// Desktop k (0-based) is the cell WS - k.
pub(super) const WS: i32 = -3000;
const WS_MAX: usize = 10;
/// Always shown, like Waybar's persistent workspaces; a click on one past the last adds desktops up to it.
const WS_SHOWN: usize = 5;

pub(super) fn is_ws(h: i32) -> bool {
    h <= WS && h > WS - WS_MAX as i32
}

/// Explorer's list of desktops: `VirtualDesktopIDs` holds their GUIDs back to back, `CurrentVirtualDesktop` the one shown.
/// (count, index of the current one); no list (one desktop, or no Explorer) is one desktop.
pub(super) fn desktops(ids: &[u8], cur: &[u8]) -> (usize, usize) {
    let n = ids.len() / 16;
    (n.max(1), ids.chunks_exact(16).position(|g| g == cur).unwrap_or(0))
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub(super) enum Step {
    Left,
    Right,
    New,
}

/// The shortcuts that go from desktop `cur` to `to` of `n`: Ctrl+Win+Left/Right a desktop at a time, and past the last one
/// Ctrl+Win+D, which adds a desktop and moves to it.
pub(super) fn steps(n: usize, cur: usize, to: usize) -> Vec<Step> {
    if to < cur {
        return vec![Step::Left; cur - to];
    }
    let last = n.max(1) - 1;
    let mut v = vec![Step::Right; to.min(last).saturating_sub(cur)];
    v.extend(std::iter::repeat_n(Step::New, to.saturating_sub(last.max(cur))));
    v
}

thread_local! {
    static DESKS: Cell<(u64, usize, usize)> = const { Cell::new((0, 1, 0)) }; // (read at ms, count, current)
}

/// (count, current), read again at most every 300 ms (the bar repaints many times a second while it animates).
pub(super) fn desktops_now() -> (usize, usize) {
    let (at, n, cur) = DESKS.get();
    let now = unsafe { now_ms() };
    if now.saturating_sub(at) < 300 {
        return (n, cur);
    }
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops";
    let get = |path: &str, name: &str| i18n::reg::values(path).into_iter().find(|v| v.0 == name).map(|v| v.2);
    let ids = get(KEY, "VirtualDesktopIDs").unwrap_or_default();
    // Windows 11 keeps the current desktop next to the list, Windows 10 under the session's key
    const SESSIONS: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo";
    let cur = get(KEY, "CurrentVirtualDesktop")
        .or_else(|| i18n::reg::subkeys(SESSIONS).iter().find_map(|s| get(&format!(r"{SESSIONS}\{s}\VirtualDesktops"), "CurrentVirtualDesktop")));
    let (n, cur) = desktops(&ids, &cur.unwrap_or_default());
    DESKS.set((now, n, cur));
    (n, cur)
}

/// Goes to desktop `to` (0-based).
pub(super) unsafe fn switch(to: usize) {
    let (n, cur) = desktops_now();
    for s in steps(n, cur, to) {
        let k = match s {
            Step::Left => VK_LEFT,
            Step::Right => VK_RIGHT,
            Step::New => VK_D,
        };
        keys(&[VK_CONTROL, VK_LWIN, k]);
    }
    DESKS.set((0, n, cur)); // read again on the next paint
}

enum Icon {
    None,
    Glyph(&'static str, u32), // Segoe Fluent Icons, when no Nerd Font is installed
    Nerd(&'static str, u32),  // a Nerd Font glyph in the segments' size
    Logo(&'static str, u32),  // Start's logo, large
    Tray(HICON),
    App(HICON, Vec<HWND>),
    Chevron,
}

struct Part {
    id: i32,
    icon: Icon,
    text: String,
    dim: bool,
    seg: Option<u32>, // a coloured pill, its text in the bar's colour; None: plain on the bar
}

struct Placed {
    part: Part,
    l: i32,
    r: i32,
}

const PAD: i32 = 7; // air inside a cell
const GAP: i32 = 4; // between plain cells
const PILL_GAP: i32 = 8; // between the desktops' and the apps' pills
const SEG_GAP: i32 = 2; // between two connected segments (Material 3's connected button group)
const SEP: i32 = 6; // between the icon and the text
const EDGE: i32 = 8; // the bar's ends

fn part(id: i32, icon: Icon, text: impl Into<String>) -> Part {
    Part { id, icon, text: text.into(), dim: false, seg: None }
}

fn seg(id: i32, icon: Icon, text: impl Into<String>, c: u32) -> Part {
    Part { seg: Some(c), ..part(id, icon, text) }
}

/// Catppuccin Mocha, 0xRRGGBB, for the segments.
fn mocha(c: u32) -> u32 {
    rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

thread_local! {
    static BIG_FONTS: Cell<([HFONT; 5], u32, u64)> = const { Cell::new(([null_mut(); 5], 0, 0)) }; // (fonts, scale bits, face hash)
    static DISK: Cell<(u64, u64)> = const { Cell::new((0, 0)) }; // (read at ms, free bytes on the system drive)
}

/// Larger fonts: [Start logo in the Nerd Font, desktop number, current desktop number in the text face, desktop icon in
/// the Nerd Font, a segment's icon in the Nerd Font]. The logo reads like an icon, not a letter.
pub(super) unsafe fn big_fonts() -> [HFONT; 5] {
    let face = ui_face();
    let key = (SCALE.get().to_bits(), face.bytes().fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64)));
    let (fonts, s, h) = BIG_FONTS.get();
    if !fonts[0].is_null() && (s, h) == key {
        return fonts;
    }
    fonts.iter().filter(|f| !f.is_null()).for_each(|&f| {
        DeleteObject(f);
    });
    let (w, nerd) = (wide(face), wide(winrust_common::style::nerd_icon_face().unwrap_or(face)));
    let f = |w: &[u16], px: i32, wt: i32| CreateFontW(-sc(px), 0, 0, 0, wt, 0, 0, 0, 1, 0, 0, 5, 0, w.as_ptr());
    let fonts = [f(&nerd, 19, 400), f(&w, 16, 500), f(&w, 16, 700), f(&nerd, 17, 400), f(&nerd, 15, 400)];
    BIG_FONTS.set((fonts, key.0, key.1));
    fonts
}

/// The desktops as Nerd Font icons when one is installed: Pac-Man on the current desktop, a ghost on every other.
pub(super) fn pacman() -> bool {
    winrust_common::style::nerd_icon_face().is_some()
}

/// A Nerd Font icon, or the Segoe one without a Nerd Font.
fn ic(nerd: &'static str, segoe: &'static str, c: u32) -> Icon {
    if pacman() { Icon::Nerd(nerd, c) } else { Icon::Glyph(segoe, c) }
}

/// The font of a cell's text: the desktops large, the clock and the segments bold, the rest small.
unsafe fn font(p: &Part, cur_ws: i32, [_, f_small, _, f_bold]: [HFONT; 4]) -> HFONT {
    let id = p.id;
    if is_ws(id) && pacman() { big_fonts()[3] } else if is_ws(id) { big_fonts()[1 + usize::from(id == cur_ws)] } else if p.seg.is_some() { f_bold } else { f_small }
}

/// Free space on the system drive, "39 GB", read again at most every 10 s.
unsafe fn disk_text() -> String {
    let (at, mut free) = DISK.get();
    let now = now_ms();
    if at == 0 || now.saturating_sub(at) > 10_000 {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + "\\";
        let mut f = 0u64;
        if windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(wide(&drive).as_ptr(), &mut f, null_mut(), null_mut()) != 0 {
            free = f;
        }
        DISK.set((now, free));
    }
    format!("{} GB", free >> 30)
}

/// A widget's text as a segment: the processor and the memory get their own icon and colour, the network speed and the
/// mods' texts the rest.
fn widget_seg(t: String) -> Part {
    let dark = pal().bg;
    let (icon, text, c) = if let Some(v) = t.strip_prefix("CPU ") {
        (ic("\u{F2DB}", "\u{E950}", dark), v.to_string(), 0xf9e2af)
    } else if let Some(v) = t.strip_prefix("RAM ") {
        (ic("\u{F035B}", "\u{E964}", dark), v.to_string(), 0xcba6f7)
    } else if t.starts_with('↓') {
        (ic("\u{F04E1}", "\u{E8AB}", dark), t, 0x94e2d5)
    } else {
        (Icon::None, t, 0xa6e3a1)
    };
    seg(NONE, icon, text, mocha(c))
}

unsafe fn parts() -> (Vec<Part>, Vec<Part>) {
    // Start wears the Arch Linux logo when a Nerd Font is installed (Iosevka NFM, JetBrainsMono NFM ...), else a menu glyph
    let start = if pacman() { Icon::Logo("\u{F303}", pal().accent) } else { Icon::Glyph("\u{E700}", pal().accent) };
    let mut left = vec![part(0, start, "")];
    let (n, cur) = desktops_now();
    left.extend((0..n.clamp(WS_SHOWN, WS_MAX)).map(|k| Part { dim: k != cur, ..part(WS - k as i32, Icon::None, if !pacman() { (k + 1).to_string() } else if k == cur { "\u{F0BAF}".into() } else { "\u{F02A0}".into() }) }));
    // the pinned apps and the open ones, as on the taskbar: a click starts a pin that is not running
    left.extend(BTNS.with_borrow(|btns| btns.iter().enumerate().take(PRIMARY_N.get()).skip(1).filter(|(_, b)| b.pin.is_some() || !b.wins.is_empty()).map(|(i, b)| {
        let ic = match b.pin {
            Some(p) => PINS.with_borrow(|pins| pins.get(p).map_or(null_mut(), |p| p.icon)),
            None => b.icon,
        };
        let ic = if ic.is_null() { b.wins.first().map_or(ic, |&w| icon_of(w)) } else { ic };
        part(i as i32, Icon::App(ic, b.wins.clone()), "")
    }).collect::<Vec<_>>()));
    // the right end, left to right: the tray, the language, the battery, then the segments and the power button
    let mut right = Vec::new();
    if tray::chevron_shown() {
        right.push(part(TAPP, Icon::Chevron, ""));
    }
    TAPPS.with_borrow(|t| {
        for (k, &ix) in bar_idx().iter().enumerate() {
            right.push(part(TAPP + k as i32 + 1, Icon::Tray(t.get(ix).map_or(null_mut(), |x| x.icon)), ""));
        }
    });
    right.push(part(LANG, ic("\u{F030C}", "\u{E765}", pal().text), LANG_LABEL.with_borrow(|l| l.clone())));
    let (pct, ac) = BAT.get();
    if pct >= 0 {
        let lvl = (pct / 10).clamp(0, 10) as usize;
        let g = if ac { "\u{F0084}" } else { ["\u{F008E}", "\u{F007A}", "\u{F007B}", "\u{F007C}", "\u{F007D}", "\u{F007E}", "\u{F007F}", "\u{F0080}", "\u{F0081}", "\u{F0082}", "\u{F0079}"][lvl] };
        let c = if pct <= 15 && !ac { 0xf38ba8 } else { 0xa6e3a1 }; // green, red when nearly empty
        right.push(seg(BAT_I, ic(g, "\u{E83F}", pal().bg), format!("{pct}%"), mocha(c)));
    }
    let dark = pal().bg;
    if opt(Opt::NoDisk) == 0 {
        right.push(seg(NONE, ic("\u{F02CA}", "\u{EDA2}", dark), disk_text(), mocha(0xf38ba8)));
    }
    right.extend(widgets::texts().into_iter().map(widget_seg));
    let (vol, muted) = VOL.get();
    let vg = if muted || vol == 0 { "\u{F0581}" } else if vol < 34 { "\u{F057F}" } else if vol < 67 { "\u{F0580}" } else { "\u{F057E}" };
    right.push(seg(VOL_I, ic(vg, "\u{E767}", dark), if vol >= 0 { vol.to_string() } else { String::new() }, mocha(0x89b4fa)));
    let ng = match net() { Link::Wifi(_) => "\u{F05A9}", Link::NoInternet(_) => "\u{F092E}", Link::Offline => "\u{F05AA}", Link::Cable => "\u{F0318}" };
    right.push(seg(WIFI_I, ic(ng, "\u{E701}", dark), "", mocha(0xfab387)));
    right.push(seg(CLOCK, ic("\u{F0150}", "\u{E823}", dark), clock_texts().0, mocha(0xb4befe)));
    right.push(part(GEAR, ic("\u{F013}", "\u{E713}", pal().dim), ""));
    right.push(part(POW_S, ic("\u{F011}", "\u{E7E8}", mocha(0xf38ba8)), ""));
    (left, right)
}

/// Widths of a cell's icon and text, each measured in the font it is drawn in.
unsafe fn widths(dc: HDC, p: &Part, cur_ws: i32, fonts: [HFONT; 4]) -> (i32, i32) {
    let icon = match p.icon {
        Icon::None => 0,
        Icon::Glyph(g, _) => text_size(dc, fonts[2], g).0,
        Icon::Nerd(g, _) => text_size(dc, big_fonts()[4], g).0,
        Icon::Logo(g, _) => text_size(dc, big_fonts()[0], g).0,
        Icon::Tray(_) => icon_sc(16),
        Icon::App(..) => icon_sc(22),
        Icon::Chevron => icon_sc(10),
    };
    let txt = if p.text.is_empty() { 0 } else { text_size(dc, font(p, cur_ws, fonts), &p.text).0 };
    (icon, txt)
}

/// Extra air inside a segment on each side: its round ends take that much.
fn cap() -> i32 {
    sc(4)
}

unsafe fn width(dc: HDC, p: &Part, cur_ws: i32, fonts: [HFONT; 4]) -> i32 {
    let (icon, txt) = widths(dc, p, cur_ws, fonts);
    let sep = if icon > 0 && txt > 0 { sc(SEP) } else { 0 };
    icon + txt + sep + 2 * sc(PAD) + if p.seg.is_some() { 2 * cap() } else { 0 }
}

/// Which pill a left cell sits on: 0 Start (none), 1 the desktops, 2 the apps.
fn left_pill(id: i32) -> u8 {
    if is_ws(id) { 1 } else if id > 0 { 2 } else { 0 }
}

/// Every cell and where it sits on a bar `w` wide.
unsafe fn layout(dc: HDC, w: i32) -> Vec<Placed> {
    let fonts = bar_fonts();
    let cur_ws = WS - desktops_now().1 as i32;
    let (left, right) = parts();
    let mut out = Vec::new();
    let (mut x, mut pill) = (sc(EDGE), 0);
    for p in left {
        if left_pill(p.id) != pill {
            pill = left_pill(p.id);
            x += sc(PILL_GAP); // the desktops and the apps each sit on a pill of their own
        }
        let pw = width(dc, &p, cur_ws, fonts);
        out.push(Placed { part: p, l: x, r: x + pw });
        x += pw + sc(GAP);
    }
    let mut x = w - sc(EDGE);
    let mut next_seg = false; // the cell right of this one is a segment
    for p in right.into_iter().rev() {
        let pw = width(dc, &p, cur_ws, fonts);
        // neighbouring segments form one connected group: only a hairline of air between them
        x += if p.seg.is_some() && next_seg { sc(GAP) - sc(SEG_GAP) } else { 0 };
        next_seg = p.seg.is_some();
        out.push(Placed { part: p, l: x - pw, r: x });
        x -= pw + sc(GAP);
    }
    out
}

unsafe fn with_layout<T>(w: i32, f: impl FnOnce(&[Placed]) -> T) -> T {
    let dc = CreateCompatibleDC(null_mut());
    let l = layout(dc, w);
    DeleteDC(dc);
    f(&l)
}

/// The cell under x on a bar `w` wide.
pub(super) unsafe fn hit(w: i32, x: i32) -> i32 {
    with_layout(w, |l| l.iter().find(|p| x >= p.l && x < p.r).map_or(NONE, |p| p.part.id))
}

/// The middle of a cell (bar coordinates), for its tooltip and panel.
pub(super) unsafe fn center(w: i32, h: i32) -> i32 {
    with_layout(w, |l| l.iter().find(|p| p.part.id == h).map_or(w / 2, |p| (p.l + p.r) / 2))
}

/// A segment of a connected group, as Material 3 draws one: the group's outer ends fully round (`round_l`, `round_r`),
/// the corners it shares with a neighbour only slightly. Smoothed.
unsafe fn segment(dc: HDC, r: RECT, c: u32, round_l: bool, round_r: bool) {
    let mut g: *mut GpGraphics = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() {
        return fill(dc, r, c, 0);
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    let (x, y, w, h) = (r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let (dl, dr) = (if round_l { h } else { sc(8) as f32 }, if round_r { h } else { sc(8) as f32 }); // corner diameters
    let mut path: *mut GpPath = null_mut();
    GdipCreatePath(FillModeAlternate, &mut path);
    GdipAddPathArc(path, x, y, dl, dl, 180.0, 90.0);
    GdipAddPathArc(path, x + w - dr, y, dr, dr, 270.0, 90.0);
    GdipAddPathArc(path, x + w - dr, y + h - dr, dr, dr, 0.0, 90.0);
    GdipAddPathArc(path, x, y + h - dl, dl, dl, 90.0, 90.0);
    GdipClosePathFigure(path);
    let mut br: *mut GpSolidFill = null_mut();
    GdipCreateSolidFill(0xFF00_0000 | (c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255), &mut br); // COLORREF -> ARGB
    windows_sys::Win32::Graphics::GdiPlus::GdipFillPath(g, br as *mut GpBrush, path);
    GdipDeleteBrush(br as *mut GpBrush);
    GdipDeletePath(path);
    GdipDeleteGraphics(g);
}

pub(super) unsafe fn paint(dc: HDC, cr: RECT, fonts: [HFONT; 4]) {
    let f_glyph = fonts[2];
    let (top, bot) = (sc(5), cr.bottom - sc(5));
    let mid = (top + bot) / 2;
    let hot = HOT.get();
    let cur_ws = WS - desktops_now().1 as i32;
    let fg = GetForegroundWindow();
    let row = |l: i32, r: i32| RECT { left: l, top, right: r, bottom: bot };
    fill(dc, cr, pal().bg, 0); // a solid strip, edge to edge
    let cells = layout(dc, cr.right);
    let pill_bg = mix(pal().bg, pal().text, 0.08);
    let segs: Vec<(i32, i32)> = cells.iter().filter(|p| p.part.seg.is_some()).map(|p| (p.l, p.r)).collect();
    let joined = |a: i32, b: i32| (0..=sc(SEG_GAP)).contains(&(b - a)); // one segment ends at a, the next starts at b
    for k in [1, 2] {
        let (l, r) = cells.iter().filter(|p| p.part.seg.is_none() && left_pill(p.part.id) == k && p.r < cr.right / 2).fold((i32::MAX, i32::MIN), |(l, r), p| (l.min(p.l), r.max(p.r)));
        if l < r {
            fill(dc, RECT { left: l - sc(4), top, right: r + sc(4), bottom: bot }, pill_bg, bot - top);
        }
    }
    for p in cells {
        let (id, r) = (p.part.id, row(p.l, p.r));
        let lit = id != NONE && (hot == id || (id == CLOCK && fly::is_open(fly::Kind::Cal)));
        match p.part.seg {
            Some(c) => {
                let (round_l, round_r) = (!segs.iter().any(|s| joined(s.1, p.l)), !segs.iter().any(|s| joined(p.r, s.0)));
                segment(dc, r, if lit { mix(c, rgb(255, 255, 255), 0.25) } else { c }, round_l, round_r);
            }
            None if id != NONE => {
                let under = if left_pill(id) != 0 && p.r < cr.right / 2 { pill_bg } else { pal().bg };
                glow(dc, id, lit, r, under, pal().hover, bot - top);
            }
            None => {}
        }
        let col = if p.part.seg.is_some() { pal().bg } else if id == cur_ws && pacman() { mocha(0xf9e2af) } else if id == cur_ws { pal().accent } else if p.part.dim { pal().dim } else { pal().text };
        if id == cur_ws && !pacman() {
            fill(dc, RECT { left: p.l + sc(4), top: bot - sc(2), right: p.r - sc(4), bottom: bot }, pal().accent, sc(1)); // the current desktop
        }
        let mut x = p.l + sc(PAD) + if p.part.seg.is_some() { cap() } else { 0 };
        let glyph = |dc: HDC, f: HFONT, g: &str, c: u32, x: &mut i32| {
            let gw = text_size(dc, f, g).0;
            SelectObject(dc, f);
            text(dc, g, row(*x, *x + gw), c, DT_LEFT);
            *x += gw + sc(SEP);
        };
        match p.part.icon {
            Icon::None => {}
            Icon::Logo(g, c) => glyph(dc, big_fonts()[0], g, c, &mut x),
            Icon::Nerd(g, c) => glyph(dc, big_fonts()[4], g, c, &mut x),
            Icon::Glyph(g, c) => glyph(dc, f_glyph, g, c, &mut x),
            Icon::App(ic, ref wins) => {
                let s = icon_sc(22);
                task_icon(dc, ic, x, mid - s / 2, s, false, wins);
                let cx = (p.l + p.r) / 2;
                if wins.contains(&fg) {
                    fill(dc, RECT { left: cx - sc(5), top: bot - sc(2), right: cx + sc(5), bottom: bot }, pal().accent, sc(1)); // the app in front
                } else if !wins.is_empty() {
                    fill(dc, RECT { left: cx - sc(1), top: bot - sc(2), right: cx + sc(1), bottom: bot }, pal().dim, sc(2)); // running; a pin alone has no mark
                }
            }
            Icon::Tray(ic) => {
                if !ic.is_null() {
                    icon_contrast::draw(dc, x, mid - icon_sc(8), ic, icon_sc(16));
                }
            }
            Icon::Chevron => {
                let open = IsWindowVisible(TRAYFLY.get()) != 0;
                chevron(dc, x + icon_sc(5), mid, icon_sc(4), if open { 0.0 } else { 180.0 }, pal().dim);
            }
        }
        if !p.part.text.is_empty() {
            let (_, tw) = widths(dc, &p.part, cur_ws, fonts);
            SelectObject(dc, font(&p.part, cur_ws, fonts));
            text(dc, &p.part.text, row(x, x + tw), col, DT_LEFT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Step::*, desktops, steps};

    #[test]
    fn the_current_desktop_is_found_in_the_list() {
        let ids: Vec<u8> = (0..48).collect();
        assert_eq!(desktops(&ids, &ids[16..32]), (3, 1));
        assert_eq!(desktops(&ids, &[9; 16]), (3, 0)); // not in the list: the first one
        assert_eq!(desktops(&[], &[]), (1, 0)); // never split: one desktop
    }

    #[test]
    fn steps_walk_to_the_desktop_and_add_the_missing_ones() {
        assert_eq!(steps(3, 2, 0), vec![Left, Left]);
        assert_eq!(steps(3, 0, 2), vec![Right, Right]);
        assert_eq!(steps(3, 1, 1), vec![]);
        assert_eq!(steps(2, 0, 4), vec![Right, New, New, New]);
        assert_eq!(steps(1, 0, 2), vec![New, New]);
        assert_eq!(steps(0, 0, 0), vec![]);
    }
}
