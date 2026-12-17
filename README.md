# riri

A Linux-rice taskbar for Windows: a Waybar-style status bar at the top, gaps around the windows, edge snapping with a
preview and dwindle tiling, like a tiling Wayland desktop. It replaces the Windows taskbar while it runs.

riri is a fork of [WinRust](https://github.com/Lemxy/WinRust) cut down to its taskbar (`topbar`) and the library it
uses (`common`). See [Credits](#credits).

## What it does

- **Waybar style:** a transparent bar at the top with dark rounded islands (Catppuccin Mocha, lavender accent):
  - Start, with the Arch Linux logo when a Nerd Font is installed.
  - The virtual desktops: Pac-Man on the current one, a ghost on the others (numbers without a Nerd Font). A click
    switches.
  - The open apps of this desktop; the one in front is underlined.
  - The clock and date in the middle, the bar settings next to them.
  - CPU, memory and network readings, the volume, wifi, battery, language and the tray on the right.
- **Gaps:** maximized and snapped windows keep 8 px (scaled) from the bar, the screen's sides and its bottom.
- **Snapping:** drag a window to the left or right edge for a half, to a corner for a quarter, to the top to maximize;
  a see-through preview shows where it goes.
- **Tiling:** Ctrl+Alt+T keeps the windows of the desktop tiled (dwindle, as in Hyprland: every new window splits the
  space of the one before it). Ctrl+Alt+F floats the window in front, or tiles it again. Drop a tiled window on
  another to swap them. Also in the bar settings: *Windows* → *Keep the windows tiled*.
- Everything else of WinRust's taskbar: the Start menu, the calendar, notifications, the network and volume panels,
  Alt+Tab, window previews, the bar settings window (gear, or right-click the bar).

## Fonts

The bar's text font comes, in this order, from `%APPDATA%\WinRust\waybar-font.txt` (one line naming an installed
font, for example `JetBrainsMono NFM`), Space Grotesk, an Iosevka or JetBrains Mono Nerd Font, Cascadia Mono, Consolas.
The logo and the desktop icons need a Nerd Font: [Iosevka or JetBrains Mono from Nerd Fonts](https://www.nerdfonts.com/font-downloads).
A change is read when the bar starts.

## Build and run

Needs Windows 10 or 11 and Rust (stable, edition 2024).

```powershell
cargo build --release
.\target\release\topbar.exe
```

The bar hides the Windows taskbar while it runs and brings it back when it is closed: `taskkill /im topbar.exe` (without `/f`, so it can clean up). To
pick the Waybar style: gear → **Theme and colors** → **Waybar**, or write `waybar` into `%ProgramData%\WinRust\style.txt`.
To start it with Windows, put a shortcut to `topbar.exe` into `shell:startup`.

Checks: `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`. The code is
hand-formatted: do not run `cargo fmt`.

## Credits

riri is built on **[WinRust](https://github.com/Lemxy/WinRust)** by Lemxy and its contributors: the taskbar, its
panels and the shared library are theirs. riri only keeps that taskbar and adds the Linux-rice parts (the Waybar style,
the window gaps, snapping with a preview, tiling). Everything else WinRust replaces (file manager, search, task manager,
installer, and more) lives in WinRust: use it for those.

## License

Like WinRust, under either of [Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option. The
copyright of the code taken from WinRust stays with its authors.
