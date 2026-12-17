//! topbar: the Ink style's bar, a floating vertical strip on the left (sumi ink, rice-paper text, a vermilion seal). From the
//! top: Start with the Arch logo, the desktops on a pill (the current one in a red seal), the window in front's title
//! running down the middle; from the bottom: shut down, the battery, volume and network, the clock as hours over
//! minutes, the apps on a pill of their own, the tray. The cells keep the taskbar's ids (an app's button index, CLOCK, WS - k ...), so clicks, menus
//! and tooltips work as on the other bars.
use super::*;
use rice::{WS, big_fonts, desktops_now, is_ws, pacman};

enum Kind {
    Logo,
    Desk(bool), // a desktop: the current one?
    App(HICON, Vec<HWND>),
    Glyph(&'static str, &'static str, u32), // Nerd Font glyph, Segoe fallback, colour
    Net,
    Tray(HICON),
    Chevron,
    Clock,
}

struct Cell {
    id: i32,
    kind: Kind,
    top: i32,
    h: i32,
}

const WS_SHOWN: usize = 5; // as many desktops as the Waybar bar shows
const WS_MAX: usize = 10;

fn cell(id: i32, kind: Kind, h: i32) -> Cell {
    Cell { id, kind, top: 0, h: sc(h) }
}

/// The cells from the top and from the bottom, each list in its own reading order.
unsafe fn cells() -> (Vec<Cell>, Vec<Cell>) {
    let mut top = vec![cell(0, Kind::Logo, 40)];
    let (n, cur) = desktops_now();
    top.extend((0..n.clamp(WS_SHOWN, WS_MAX)).map(|k| cell(WS - k as i32, Kind::Desk(k == cur), 32)));
    let apps = BTNS.with_borrow(|btns| btns.iter().enumerate().take(PRIMARY_N.get()).skip(1).filter(|(_, b)| b.pin.is_some() || !b.wins.is_empty()).map(|(i, b)| {
        let ic = match b.pin {
            Some(p) => PINS.with_borrow(|pins| pins.get(p).map_or(null_mut(), |p| p.icon)),
            None => b.icon,
        };
        let ic = if ic.is_null() { b.wins.first().map_or(ic, |&w| icon_of(w)) } else { ic };
        cell(i as i32, Kind::App(ic, b.wins.clone()), 32)
    }).collect::<Vec<_>>());
    let mut bottom = Vec::new();
    if tray::chevron_shown() {
        bottom.push(cell(TAPP, Kind::Chevron, 22));
    }
    TAPPS.with_borrow(|t| {
        for (k, &ix) in bar_idx().iter().enumerate() {
            bottom.push(cell(TAPP + k as i32 + 1, Kind::Tray(t.get(ix).map_or(null_mut(), |x| x.icon)), 28));
        }
    });
    bottom.extend(apps); // the apps' pill sits right above the clock
    bottom.push(cell(CLOCK, Kind::Clock, 66));
    bottom.push(cell(WIFI_I, Kind::Net, 30));
    let (vol, muted) = VOL.get();
    let vg = if muted || vol == 0 { "\u{F0581}" } else if vol < 34 { "\u{F057F}" } else if vol < 67 { "\u{F0580}" } else { "\u{F057E}" };
    bottom.push(cell(VOL_I, Kind::Glyph(vg, "\u{E767}", pal().text), 30));
    let (pct, ac) = BAT.get();
    if pct >= 0 {
        let g = if ac { "\u{F0084}" } else { ["\u{F008E}", "\u{F007A}", "\u{F007B}", "\u{F007C}", "\u{F007D}", "\u{F007E}", "\u{F007F}", "\u{F0080}", "\u{F0081}", "\u{F0082}", "\u{F0079}"][(pct / 10).clamp(0, 10) as usize] };
        bottom.push(cell(BAT_I, Kind::Glyph(g, "\u{E83F}", if pct <= 15 && !ac { pal().accent } else { pal().text }), 30));
    }
    bottom.push(cell(GEAR, Kind::Glyph("\u{F013}", "\u{E713}", pal().dim), 30));
    bottom.push(cell(POW_S, Kind::Glyph("\u{F011}", "\u{E7E8}", pal().accent), 36));
    (top, bottom)
}

/// Every cell placed on a bar `h` high: the top ones down from the top, the bottom ones up from the bottom (the list read
/// top to bottom). Returns them and the free stretch between the two groups, for the title.
unsafe fn layout(h: i32) -> (Vec<Cell>, (i32, i32)) {
    let (top, bottom) = cells();
    let mut out = Vec::new();
    let mut y = sc(6);
    for (k, mut c) in top.into_iter().enumerate() {
        if k == 1 {
            y += sc(12); // the desktops' pill starts below the logo
        }
        c.top = y;
        y += c.h;
        out.push(c);
    }
    let free_top = y + sc(8);
    let mut y = h - sc(6);
    let mut was_app = false;
    for mut c in bottom.into_iter().rev() {
        let app = matches!(c.kind, Kind::App(..));
        if app != was_app {
            y -= sc(12); // air around the apps' pill
        }
        was_app = app;
        y -= c.h;
        c.top = y;
        out.push(c);
    }
    (out, (free_top, y - sc(8)))
}

/// The cell under y on a bar `h` high.
pub(super) unsafe fn hit(h: i32, y: i32) -> i32 {
    layout(h).0.iter().find(|c| y >= c.top && y < c.top + c.h).map_or(NONE, |c| c.id)
}

/// The middle of a cell (bar coordinates, along its height), for its tooltip and panel.
pub(super) unsafe fn center(h: i32, id: i32) -> i32 {
    layout(h).0.iter().find(|c| c.id == id).map_or(h / 2, |c| c.top + c.h / 2)
}

/// The title of the window in front, or "Desktop" when no app is.
unsafe fn title() -> String {
    let fg = GetForegroundWindow();
    let mine = BTNS.with_borrow(|b| b.iter().any(|b| b.wins.contains(&fg)));
    let mut buf = [0u16; 256];
    let n = if mine { GetWindowTextW(fg, buf.as_mut_ptr(), buf.len() as i32) } else { 0 };
    if n > 0 { String::from_utf16_lossy(&buf[..n as usize]) } else { t!("Рабочий стол", "Desktop", ja: "デスクトップ", pt: "Área de trabalho", zh: "桌面").to_string() }
}

/// Text running down the bar under a glyph, its tops facing right, the two centred on x and on the middle of `span`
/// (top, bottom) when they fit there; the text is cut to the span.
unsafe fn down_text(dc: HDC, glyph: (HFONT, &str), s: &str, x: i32, span: (i32, i32), mid: i32, c: u32) {
    let (gap, icon) = (sc(6), sc(24));
    let room = span.1 - span.0 - icon - gap;
    let face = wide(ui_face());
    let f = CreateFontW(-sc(14), 0, 2700, 2700, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr()); // escapement 270°: downwards
    let plain = CreateFontW(-sc(14), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
    // shortcut: cuts by characters until it fits, enough for a title; a long one ends in "…"
    let mut t: Vec<char> = s.chars().collect();
    while !t.is_empty() && text_size(dc, plain, &t.iter().collect::<String>()).0 > room {
        t.pop();
        if t.len() > 1 {
            t.pop();
            t.push('…');
        }
    }
    let (tw, th) = text_size(dc, plain, &t.iter().collect::<String>());
    let block = icon + gap + tw;
    let top = (mid - block / 2).clamp(span.0, (span.1 - block).max(span.0));
    SelectObject(dc, glyph.0);
    text(dc, glyph.1, RECT { left: x - icon, top, right: x + icon, bottom: top + icon }, c, DT_CENTER);
    let y = top + icon + gap;
    let old = SelectObject(dc, f);
    SetTextColor(dc, c);
    let w = wide(&t.iter().collect::<String>());
    TextOutW(dc, x + th / 2, y, w.as_ptr(), w.len() as i32 - 1);
    SelectObject(dc, old);
    DeleteObject(f);
    DeleteObject(plain);
}

pub(super) unsafe fn paint(dc: HDC, cr: RECT, fonts: [HFONT; 4]) {
    let [_, f_small, f_glyph, f_bold] = fonts;
    let (w, h) = (cr.right, cr.bottom);
    let cx = w / 2;
    let hot = HOT.get();
    let fg = GetForegroundWindow();
    fill(dc, cr, pal().bg, 0); // DWM rounds the window's corners
    let (cells, (free_top, free_bot)) = layout(h);
    // the desktops and the apps each on a pill of their own
    for apps in [false, true] {
        let (pt, pb) = cells.iter().filter(|c| if apps { matches!(c.kind, Kind::App(..)) } else { is_ws(c.id) }).fold((i32::MAX, i32::MIN), |(t, b), c| (t.min(c.top), b.max(c.top + c.h)));
        if pt < pb {
            fill(dc, RECT { left: sc(5), top: pt - sc(4), right: w - sc(5), bottom: pb + sc(4) }, pal().hover, w - sc(10));
        }
    }
    let nerd = |g: &'static str, fallback: &'static str| if pacman() { (big_fonts()[4], g) } else { (f_glyph, fallback) };
    for c in &cells {
        let r = RECT { left: sc(4), top: c.top, right: w - sc(4), bottom: c.top + c.h };
        let mid = c.top + c.h / 2;
        if c.id != NONE && !matches!(c.kind, Kind::Desk(true)) {
            let under = if is_ws(c.id) || matches!(c.kind, Kind::App(..)) { pal().hover } else { pal().bg };
            glow(dc, c.id, hot == c.id || (c.id == CLOCK && fly::is_open(fly::Kind::Cal)), RECT { left: sc(7), top: c.top + sc(1), right: w - sc(7), bottom: c.top + c.h - sc(1) }, under, pal().active, w);
        }
        match c.kind {
            Kind::Logo => {
                let (f, g) = if pacman() { (big_fonts()[0], "\u{F303}") } else { (f_glyph, "\u{E700}") };
                SelectObject(dc, f);
                text(dc, g, r, pal().text, DT_CENTER);
            }
            Kind::Desk(cur) => {
                if cur {
                    let d = sc(26);
                    fill(dc, RECT { left: cx - d / 2, top: mid - d / 2, right: cx + d / 2, bottom: mid + d / 2 }, pal().accent, d); // the red seal
                }
                let col = if cur { pal().bg } else { pal().text };
                if pacman() {
                    SelectObject(dc, big_fonts()[4]);
                    text(dc, if cur { "\u{F0BAF}" } else { "\u{F02A0}" }, r, col, DT_CENTER);
                } else {
                    SelectObject(dc, f_bold);
                    text(dc, &((WS - c.id) + 1).to_string(), r, col, DT_CENTER);
                }
            }
            Kind::App(ic, ref wins) => {
                let s = icon_sc(20);
                task_icon(dc, ic, cx - s / 2, mid - s / 2, s, false, wins);
                if wins.contains(&fg) {
                    fill(dc, RECT { left: sc(6), top: mid - sc(5), right: sc(8), bottom: mid + sc(5) }, pal().accent, sc(2)); // the app in front
                } else if !wins.is_empty() {
                    fill(dc, RECT { left: sc(6), top: mid - sc(1), right: sc(8), bottom: mid + sc(1) }, pal().dim, sc(2));
                }
            }
            Kind::Glyph(g, fallback, col) => {
                let (f, g) = nerd(g, fallback);
                SelectObject(dc, f);
                text(dc, g, r, col, DT_CENTER);
            }
            Kind::Net => net_icon(dc, cx, mid, icon_sc(16), f_glyph),
            Kind::Tray(ic) => {
                if !ic.is_null() {
                    icon_contrast::draw(dc, cx - icon_sc(8), mid - icon_sc(8), ic, icon_sc(16));
                }
            }
            Kind::Chevron => {
                let open = IsWindowVisible(TRAYFLY.get()) != 0;
                chevron(dc, cx, mid, icon_sc(4), if open { 180.0 } else { 0.0 }, pal().dim);
            }
            Kind::Clock => {
                // a calendar glyph over the hours over the minutes, as a vertical bar can fit them
                let (f, g) = nerd("\u{F00ED}", "\u{E787}");
                SelectObject(dc, f);
                text(dc, g, RECT { bottom: c.top + sc(22), ..r }, pal().text, DT_CENTER);
                let time = clock_texts().0;
                let (hh, mm) = time.split_once(':').map_or((time.as_str(), ""), |(a, b)| (a, b));
                let mm: String = mm.chars().take(2).collect();
                SelectObject(dc, f_small);
                text(dc, hh.trim(), RECT { top: c.top + sc(22), bottom: c.top + sc(44), ..r }, pal().text, DT_CENTER);
                text(dc, &mm, RECT { top: c.top + sc(42), bottom: c.top + sc(64), ..r }, pal().text, DT_CENTER);
            }
        }
    }
    // the window in front under a monitor glyph, in the middle of the bar
    if free_bot - free_top > sc(60) {
        down_text(dc, nerd("\u{F0379}", "\u{E7F4}"), &title(), cx, (free_top, free_bot), h / 2, pal().dim);
    }
}
