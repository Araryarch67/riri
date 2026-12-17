//! topbar: the Waybar style's status bar. A thin strip instead of a taskbar: Start, the virtual desktops and the open apps on
//! the left, the time and day in the middle, the readings (processor, memory, network, volume, Wi-Fi, battery, language) and
//! the tray icons on the right, each group on an island of its own over a see-through bar. The cells keep the ids of the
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
    Glyph(&'static str, u32),
    Nerd(&'static str, u32), // a Nerd Font glyph, drawn in the text font that carries it
    Net,
    Tray(HICON),
    App(HICON, Vec<HWND>),
    Chevron,
}

struct Part {
    id: i32,
    icon: Icon,
    text: String,
    sub: String, // dimmed, after the text (the clock's day)
    dim: bool,
    group: u8, // cells of one group share an island
}

struct Placed {
    part: Part,
    l: i32,
    r: i32,
}

const PAD: i32 = 7; // air inside a cell
const GAP: i32 = 4; // between cells
const SEP: i32 = 6; // between the text and its icon or its dimmed tail
const ISLE: i32 = 12; // between two islands
const ISLE_PAD: i32 = 4; // an island reaches this far past its outer cells

fn part(id: i32, icon: Icon, text: impl Into<String>) -> Part {
    Part { id, icon, text: text.into(), sub: String::new(), dim: false, group: 0 }
}

fn grouped(mut v: Vec<Part>, g: u8) -> Vec<Part> {
    v.iter_mut().for_each(|p| p.group = g);
    v
}

/// An island's colour: never the bar's own background, which `present` turns see-through (alpha 0 in this style).
pub(super) fn isle() -> u32 {
    mix(pal().bg, pal().line, 0.12) // a step off the background: dark, but still a different colour
}

/// "Thu 17": the short day name and the day of the month, in the user's language.
unsafe fn day_text() -> String {
    let t = display_now();
    let mut buf = [0u16; 64];
    let fmt = wide("ddd d");
    let n = windows_sys::Win32::Globalization::GetDateFormatW(0x0400 /* LOCALE_USER_DEFAULT */, 0, &t, fmt.as_ptr(), buf.as_mut_ptr(), buf.len() as i32);
    if n > 1 { String::from_utf16_lossy(&buf[..n as usize - 1]) } else { String::new() }
}

thread_local! {
    static BIG_FONTS: Cell<([HFONT; 4], u32, u64)> = const { Cell::new(([null_mut(); 4], 0, 0)) }; // (fonts, scale bits, face hash)
}

/// Larger fonts: [Start logo in the Nerd Font, desktop number, current desktop number in the text face, desktop icon in
/// the Nerd Font]. The logo reads like an icon, not a letter, and the numbers like Waybar's workspace buttons.
unsafe fn big_fonts() -> [HFONT; 4] {
    let face = ui_face();
    let key = (SCALE.get().to_bits(), face.bytes().fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64)));
    let (fonts, s, h) = BIG_FONTS.get();
    if !fonts[0].is_null() && (s, h) == key {
        return fonts;
    }
    fonts.iter().filter(|f| !f.is_null()).for_each(|&f| {
        DeleteObject(f);
    });
    let (w, nerd) = (wide(face), wide(winrust_common::style::nerd_face().unwrap_or(face)));
    let f = |w: &[u16], px: i32, wt: i32| CreateFontW(-sc(px), 0, 0, 0, wt, 0, 0, 0, 1, 0, 0, 5, 0, w.as_ptr());
    let fonts = [f(&nerd, 22, 400), f(&w, 16, 500), f(&w, 16, 700), f(&nerd, 20, 400)];
    BIG_FONTS.set((fonts, key.0, key.1));
    fonts
}

unsafe fn logo_font() -> HFONT {
    big_fonts()[0]
}

/// The desktops as Nerd Font icons when one is installed: Pac-Man on the current desktop, a ghost on every other.
fn pacman() -> bool {
    winrust_common::style::nerd_face().is_some()
}

/// The font of a cell's text: the desktops large, the clock bold, the readings small.
unsafe fn font(id: i32, cur_ws: i32, [_, f_small, _, f_bold]: [HFONT; 4]) -> HFONT {
    if is_ws(id) && pacman() { big_fonts()[3] } else if is_ws(id) { big_fonts()[1 + usize::from(id == cur_ws)] } else if id == CLOCK { f_bold } else { f_small }
}

unsafe fn parts() -> (Vec<Part>, Part, Vec<Part>) {
    // Start wears the Arch Linux logo when a Nerd Font is installed (Iosevka NFM, JetBrainsMono NFM ...), else a menu glyph
    let start = if pacman() { Icon::Nerd("\u{F303}", pal().accent) } else { Icon::Glyph("\u{E700}", pal().accent) };
    let mut left = grouped(vec![part(0, start, "")], 0);
    let (n, cur) = desktops_now();
    left.extend(grouped((0..n.clamp(WS_SHOWN, WS_MAX)).map(|k| Part { dim: k != cur, ..part(WS - k as i32, Icon::None, if !pacman() { (k + 1).to_string() } else if k == cur { "\u{F0BAF}".into() } else { "\u{F02A0}".into() }) }).collect(), 1));
    // the open apps (pins that are not running stay off: this is a switcher, not a launcher)
    let apps: Vec<Part> = BTNS.with_borrow(|btns| btns.iter().enumerate().take(PRIMARY_N.get()).skip(1).filter(|(_, b)| !b.wins.is_empty()).map(|(i, b)| {
        let ic = match b.pin {
            Some(p) => PINS.with_borrow(|pins| pins.get(p).map_or(null_mut(), |p| p.icon)),
            None => b.icon,
        };
        let ic = if ic.is_null() { b.wins.first().map_or(ic, |&w| icon_of(w)) } else { ic };
        part(i as i32, Icon::App(ic, b.wins.clone()), "")
    }).collect());
    left.extend(grouped(apps, 6));
    let center = Part { sub: day_text(), group: 2, ..part(CLOCK, Icon::None, clock_texts().0) };
    let mut right = grouped(widgets::texts().into_iter().map(|t| Part { dim: true, ..part(NONE, Icon::None, t) }).collect(), 3);
    let (vol, muted) = VOL.get();
    let vg = if muted || vol == 0 { "\u{E74F}" } else if vol < 34 { "\u{E993}" } else if vol < 67 { "\u{E994}" } else { "\u{E995}" };
    right.push(Part { group: 4, ..part(VOL_I, Icon::Glyph(vg, if muted { BAD } else { pal().text }), if vol >= 0 { format!("{vol}%") } else { String::new() }) });
    let mut sys = vec![part(WIFI_I, Icon::Net, "")];
    let (pct, ac) = BAT.get();
    if pct >= 0 {
        let g = if ac { "\u{E945}" } else { ["\u{E850}", "\u{E851}", "\u{E852}", "\u{E853}", "\u{E854}", "\u{E855}", "\u{E856}", "\u{E857}", "\u{E858}", "\u{E859}", "\u{E83F}"][(pct / 10).clamp(0, 10) as usize] };
        let col = if ac { GOOD } else if pct <= 15 { BAD } else { pal().text };
        sys.push(part(BAT_I, Icon::Glyph(g, col), format!("{pct}%")));
    }
    sys.push(part(LANG, Icon::None, LANG_LABEL.with_borrow(|l| l.clone())));
    if tray::chevron_shown() {
        sys.push(part(TAPP, Icon::Chevron, ""));
    }
    TAPPS.with_borrow(|t| {
        for (k, &ix) in bar_idx().iter().enumerate() {
            sys.push(part(TAPP + k as i32 + 1, Icon::Tray(t.get(ix).map_or(null_mut(), |x| x.icon)), ""));
        }
    });
    right.extend(grouped(sys, 5));
    (left, center, right)
}

/// Widths of a cell's icon, text and dimmed tail, each measured in the font it is drawn in.
unsafe fn widths(dc: HDC, p: &Part, cur_ws: i32, fonts: [HFONT; 4]) -> (i32, i32, i32) {
    let icon = match p.icon {
        Icon::None => 0,
        Icon::Glyph(g, _) => text_size(dc, fonts[2], g).0,
        Icon::Nerd(g, _) => text_size(dc, logo_font(), g).0,
        Icon::Net | Icon::Tray(_) => icon_sc(16),
        Icon::App(..) => icon_sc(18),
        Icon::Chevron => icon_sc(10),
    };
    let txt = if p.text.is_empty() { 0 } else { text_size(dc, font(p.id, cur_ws, fonts), &p.text).0 };
    let sub = if p.sub.is_empty() { 0 } else { text_size(dc, fonts[1], &p.sub).0 };
    (icon, txt, sub)
}

unsafe fn width(dc: HDC, p: &Part, cur_ws: i32, fonts: [HFONT; 4]) -> i32 {
    let (icon, txt, sub) = widths(dc, p, cur_ws, fonts);
    let seps = [icon > 0 && txt > 0, sub > 0].iter().filter(|&&s| s).count() as i32;
    icon + txt + sub + seps * sc(SEP) + 2 * sc(PAD)
}

/// Every cell and where it sits on a bar `w` wide.
unsafe fn layout(dc: HDC, w: i32) -> Vec<Placed> {
    let fonts = bar_fonts();
    let cur_ws = WS - desktops_now().1 as i32;
    let (left, center, right) = parts();
    let mut out = Vec::new();
    let (mut x, mut g) = (sc(ISLE_PAD), 0);
    for p in left {
        if p.group != g {
            (x, g) = (x - sc(GAP) + sc(ISLE + 2 * ISLE_PAD), p.group);
        }
        let pw = width(dc, &p, cur_ws, fonts);
        out.push(Placed { part: p, l: x, r: x + pw });
        x += pw + sc(GAP);
    }
    let (mut x, mut g) = (w - sc(ISLE_PAD), u8::MAX);
    for p in right.into_iter().rev() {
        if g != u8::MAX && p.group != g {
            x -= sc(ISLE + 2 * ISLE_PAD) - sc(GAP);
        }
        g = p.group;
        let pw = width(dc, &p, cur_ws, fonts);
        out.push(Placed { part: p, l: x - pw, r: x });
        x -= pw + sc(GAP);
    }
    let cw = width(dc, &center, cur_ws, fonts);
    out.push(Placed { part: center, l: (w - cw) / 2, r: (w + cw) / 2 });
    // the bar's settings in an island of its own right of the clock, which stays centered
    let gear = part(GEAR, Icon::Glyph("\u{E713}", pal().text), "");
    let (gl, gw) = ((w + cw) / 2 + sc(ISLE + 2 * ISLE_PAD), width(dc, &gear, cur_ws, fonts));
    out.push(Placed { part: Part { group: 7, ..gear }, l: gl, r: gl + gw });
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

pub(super) unsafe fn paint(dc: HDC, cr: RECT, fonts: [HFONT; 4]) {
    let f_glyph = fonts[2];
    let (top, bot) = (sc(3), cr.bottom - sc(3));
    let mid = (top + bot) / 2;
    let hot = HOT.get();
    let cur_ws = WS - desktops_now().1 as i32;
    let fg = GetForegroundWindow();
    let row = |l: i32, r: i32| RECT { left: l, top, right: r, bottom: bot };
    let cells = layout(dc, cr.right);
    for g in 0..=7 {
        let (l, r) = cells.iter().filter(|p| p.part.group == g).fold((i32::MAX, i32::MIN), |(l, r), p| (l.min(p.l), r.max(p.r)));
        if l < r {
            fill(dc, RECT { left: l - sc(ISLE_PAD), top: sc(2), right: r + sc(ISLE_PAD), bottom: cr.bottom - sc(2) }, isle(), sc(18)); // the diameter of the corners
        }
    }
    for p in cells {
        let (id, r) = (p.part.id, row(p.l, p.r));
        if id != NONE {
            glow(dc, id, hot == id || (id == CLOCK && fly::is_open(fly::Kind::Cal)), r, isle(), pal().hover, sc(6));
        }
        if id == cur_ws && !pacman() {
            // the current desktop: a thin box around its numeral, like Waybar's active workspace
            let b = RECT { left: p.l + sc(2), top: top + sc(2), right: p.r - sc(2), bottom: bot - sc(2) };
            fill(dc, b, pal().accent, sc(4));
            fill(dc, RECT { left: b.left + sc(1).max(1), top: b.top + sc(1).max(1), right: b.right - sc(1).max(1), bottom: b.bottom - sc(1).max(1) }, isle(), sc(3));
        }
        let col = if id == cur_ws && pacman() { rgb(249, 226, 175) /* Catppuccin yellow */ } else if id == cur_ws { pal().accent } else if p.part.dim { pal().dim } else { pal().text };
        let mut x = p.l + sc(PAD);
        match p.part.icon {
            Icon::None => {}
            Icon::Nerd(g, c) => {
                let gw = text_size(dc, logo_font(), g).0;
                SelectObject(dc, logo_font());
                text(dc, g, row(x, x + gw), c, DT_LEFT);
                x += gw + sc(SEP);
            }
            Icon::Glyph(g, c) => {
                let gw = text_size(dc, f_glyph, g).0;
                SelectObject(dc, f_glyph);
                text(dc, g, row(x, x + gw), c, DT_LEFT);
                x += gw + sc(SEP);
            }
            Icon::Net => {
                net_icon(dc, x + icon_sc(8), mid, icon_sc(16), f_glyph);
                x += icon_sc(16) + sc(SEP);
            }
            Icon::App(ic, ref wins) => {
                let s = icon_sc(18);
                task_icon(dc, ic, x, mid - s / 2, s, false, wins);
                if wins.contains(&fg) {
                    let cx = (p.l + p.r) / 2;
                    fill(dc, RECT { left: cx - sc(5), top: bot - sc(2), right: cx + sc(5), bottom: bot }, pal().accent, sc(1)); // the app in front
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
        let (_, tw, _) = widths(dc, &p.part, cur_ws, fonts);
        if !p.part.text.is_empty() {
            SelectObject(dc, font(id, cur_ws, fonts));
            text(dc, &p.part.text, row(x, x + tw), col, DT_LEFT);
        }
        if !p.part.sub.is_empty() {
            SelectObject(dc, fonts[1]);
            text(dc, &p.part.sub, row(x + tw + sc(SEP), p.r), pal().dim, DT_LEFT);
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
