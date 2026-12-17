# riri

[![build](https://github.com/Araryarch67/riri/actions/workflows/build.yml/badge.svg)](https://github.com/Araryarch67/riri/actions/workflows/build.yml)

A Linux-rice taskbar for Windows: a Waybar-style status bar at the bottom, gaps and coloured borders around the
windows, and edge snapping with a preview. It replaces the Windows taskbar while it runs.

riri is a fork of [WinRust](https://github.com/Lemxy/WinRust) cut down to its taskbar (`topbar`), four of its apps
(`apps/`) and the library they use (`common`). See [Credits](#credits).

## What it does

- **Waybar style:** a solid dark strip along the bottom (Catppuccin Mocha), its icons from a Nerd Font:
  - Start, with the Arch Linux logo.
  - The virtual desktops on a pill: Pac-Man on the current one, a ghost on the others (numbers without a Nerd Font). A click
    switches.
  - The apps pinned to the Windows taskbar and the open apps of this desktop; a dot marks a running one, a line the one
    in front.
  - On the right: the tray and the language, then a connected group of coloured pills (Material 3 style) for the
    battery, the free disk space, the processor, memory and network speed widgets, the volume, the network and the
    clock, then the bar settings (gear) and shut down.
- **Ink style** (pick it under Theme and colors): a dark, floating bar down the left edge, sumi ink with a red
  seal. From the top: Start, the desktops on a pill, the title of the window in front running down the middle; at the
  bottom the tray, the apps on a pill of their own, the clock (hours over minutes), the network, volume, battery,
  settings and shut down.
- **Launcher:** Start opens like rofi: the wallpaper on the left, the search field and the apps on the right. Settings →
  Start menu → Rofi-style launcher switches back to the classic Start.
- **Borders:** every app window gets a coloured border, the accent on the one in front, and square corners (Windows 11).
- **Workspaces keep their apps:** an app that hides to the tray (Discord) and shows again on another desktop is moved
  back to its own. This uses an undocumented Windows interface (Windows 11 24H2's); on other builds nothing moves.
- **Gaps:** maximized and snapped windows keep 8 px (scaled) from the bar and the screen's other edges.
- **Snapping:** drag a window to the left or right edge for a half, to a corner for a quarter, to the top to maximize;
  a see-through preview shows where it goes.
- **Tile once:** Ctrl+Alt+T (or *Windows* → *Tile the open windows* in the bar settings) puts the open windows side by
  side.
- Everything else of WinRust's taskbar: the Start menu, the calendar, notifications, the network and volume panels,
  Alt+Tab, window previews, the bar settings window (gear, or right-click the bar).

## Apps

Built into the same folder as the bar, and found there by it. Nothing is installed: while the bar runs, its shortcuts
open these instead of Windows' own apps, which stay on the system as they are.

- **rust-explorer** (Files): a file manager with tabs. Win+E and the bar's "Show in folder" open it.
- **rtaskmgr-win32** (Task Manager): Ctrl+Shift+Esc and the bar's Task Manager items open it.
- **rust-settings** (Settings): the bar's Settings items and Win+I open it.
- **rs-du**: the disk cleaner behind the bar menu's "Disk Cleaner" item.

The first three are also listed in Start, marked "(riri)". What WinRust's installer adds on top (rust-explorer as the
desktop, taskmgr.exe redirected for every program) is not part of riri.

## Fonts

The bar's text font comes, in this order, from `%APPDATA%\WinRust\waybar-font.txt` (one line naming an installed
font, for example `JetBrainsMono NFM`), Space Grotesk, an Iosevka or JetBrains Mono Nerd Font, Cascadia Mono, Consolas.
The bar's icons need a Nerd Font (without one it falls back to Segoe icons and desktop numbers): [Iosevka or JetBrains Mono from Nerd Fonts](https://www.nerdfonts.com/font-downloads).
A change is read when the bar starts.

## Install

Download `riri-setup-<version>.exe` from [Releases](https://github.com/Araryarch67/riri/releases) (or, for the latest
build of `main`, from the newest [build run](https://github.com/Araryarch67/riri/actions/workflows/build.yml)'s
artifacts) and run it. It installs into `Program Files\riri` with Start menu shortcuts and asks for administrator rights.
"Start riri when I sign in" adds a `riri` scheduled task that starts the bar elevated at sign-in. Uninstalling (Settings →
Apps, or "Uninstall riri" in Start) closes the bar, so the Windows taskbar comes back, and removes the task.

The installer is not signed: SmartScreen may warn before it runs.

## Build and run

Needs Windows 10 or 11 and Rust (stable, edition 2024).

```powershell
cargo build --release
.\target\release\topbar.exe
```

The bar hides the Windows taskbar while it runs and brings it back when it is closed: `taskkill /im topbar.exe` (without `/f`, so it can clean up). The
bar offers the Waybar and Ink styles: WinRust's other themes are left out of riri for now.
To start it with Windows, put a shortcut to `topbar.exe` into `shell:startup`.

Checks: `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`. The code is
hand-formatted: do not run `cargo fmt`.

## Credits

riri is built on **[WinRust](https://github.com/Lemxy/WinRust)** by Lemxy and its contributors: the taskbar, its
panels, the apps in `apps/` and the shared library are theirs. riri keeps those and adds the Linux-rice parts (the
Waybar and Ink styles, the rofi-style launcher, the window gaps and borders, snapping with a preview). The rest of
WinRust (search, the installer, wintools and more) lives in WinRust: use it for those.

## License

Like WinRust, under either of [Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option. The
copyright of the code taken from WinRust stays with its authors.
