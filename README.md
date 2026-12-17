<div align="center">

# riri

<p>
  <a href="https://github.com/Araryarch67/riri/actions/workflows/build.yml"><img alt="build" src="https://github.com/Araryarch67/riri/actions/workflows/build.yml/badge.svg"></a>
  <a href="https://github.com/Araryarch67/riri/releases/latest"><img alt="release" src="https://img.shields.io/github/v/release/Araryarch67/riri"></a>
  <a href="#license"><img alt="license" src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue"></a>
  <img alt="platform" src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-informational">
</p>

**A Linux rice for Windows.** riri replaces the Windows taskbar with a Waybar-style status bar, opens Start as a
rofi-like launcher, and gives your windows gaps, coloured borders and edge snapping. It is written in Rust on top of
the Win32 API, with no Electron and no runtime to install.

</div>

> [!NOTE]
> riri is a side project: an experiment in making Windows look and feel like a riced Linux desktop. It is used daily
> by its author, but it is not a product. Expect rough edges, and keep a way back (see [Uninstall](#uninstall)).

## Features

### The bar

- **Waybar style:** a solid strip along the bottom in Catppuccin Mocha. From left to right: Start with the Arch logo,
  the virtual desktops (Pac-Man on the current one, ghosts on the others), the pinned and open apps, then the tray and a
  connected group of Material 3 pills for battery, disk, CPU, memory, network speed, volume, network and the clock.
- **Ink style:** a dark bar floating down the left edge with a vermilion accent: the desktops at the top, the title of
  the window in front running down the middle, the apps, the clock and the controls at the bottom.
- Icons from a [Nerd Font](#fonts). The bar's settings (gear, or right-click the bar) pick the style, colours, size
  and widgets.

### The desktop

- **Launcher:** Start opens like rofi, in the middle of the screen: your wallpaper on the left, search and apps on the
  right, lock / sleep / restart / shut down below. Ctrl+Shift+Enter runs the selected app as administrator.
- **Borders:** every app window gets a coloured border (the accent on the one in front) and square corners.
- **Gaps and snapping:** maximized and snapped windows keep a gap from the edges; drag a window to an edge or corner
  for a half or a quarter, with a preview. Ctrl+Alt+T tiles the open windows once.
- **Workspaces keep their apps:** an app that hides to the tray (Discord, for example) and reappears on another desktop
  is moved back to its own.
- **Games are left alone:** while a fullscreen app is in front, the Win key does not open Start and riri does not move
  or restyle any window.

### Apps

riri ships four apps from WinRust. The three with a window follow the bar's theme, and the bar's shortcuts open them
instead of Windows' own:

| App | Replaces | Opened by |
|---|---|---|
| **rust-explorer** | File Explorer | Win+E, "Show in folder", *Files (riri)* in Start |
| **rtaskmgr-win32** | Task Manager | Ctrl+Shift+Esc, the bar menu, *Task Manager (riri)* in Start |
| **rust-settings** | Settings | Win+I, the bar's settings links, *Settings (riri)* in Start |
| **rs-du** | Disk Cleanup | *Disk Cleaner* in the bar menu |

Windows' own apps stay installed and untouched; riri only changes what its shortcuts open while it runs.

## Install

1. Download `riri-setup-<version>.exe` from the [latest release](https://github.com/Araryarch67/riri/releases/latest).
2. Run it. It installs into `Program Files\riri` and asks for administrator rights.
3. Optionally tick **Start riri when I sign in**. This adds a `riri` scheduled task that starts the bar elevated at
   sign-in, so its shortcuts also work over administrator windows.

The installer is not code-signed, so SmartScreen may warn before it runs (*More info* → *Run anyway*).

Builds of every commit to `main` are attached to the [build runs](https://github.com/Araryarch67/riri/actions/workflows/build.yml)
as artifacts.

### Uninstall

*Settings → Apps → riri*, or *Uninstall riri* in Start. The bar is closed first, so the Windows taskbar comes back, and
the sign-in task is removed.

If the taskbar is ever left hidden, close the bar from PowerShell: `taskkill /im topbar.exe` (without `/f`, so it can
restore the taskbar). If that fails: Ctrl+Shift+Esc → *Run new task* → `explorer.exe`.

## Fonts

The icons need a Nerd Font; without one the bar falls back to Windows' own icons and numbered desktops. Install
[JetBrains Mono or Iosevka from Nerd Fonts](https://www.nerdfonts.com/font-downloads) and restart the bar.

The text font is, in order: the font named in `%APPDATA%\WinRust\waybar-font.txt` (one line, for example
`JetBrainsMono NFM`), Space Grotesk, an Iosevka or JetBrains Mono Nerd Font, Cascadia Mono, Consolas.

## Build from source

Requires Windows 10 or 11 and Rust stable (1.88 or newer, MSVC toolchain).

```powershell
git clone https://github.com/Araryarch67/riri.git
cd riri
cargo build --release
.\target\release\topbar.exe
```

All five programs end up in `target\release`; the bar finds the apps next to itself. The installer is built by
[Inno Setup 6](https://jrsoftware.org/isinfo.php) from `installer\riri.iss` (see the comment at its top).

### Project layout

| Path | What it is |
|---|---|
| `topbar/` | The bar, the launcher and the panels |
| `apps/` | rust-explorer, rtaskmgr-win32, rust-settings and rs-du |
| `common/` | The library they share: styles, translations, Windows helpers |
| `installer/` | The Inno Setup script |
| `.github/workflows/` | CI: clippy, tests, release build and installer; tags publish releases |

## Contributing

Issues and pull requests are welcome. Keep a pull request to one change and run the checks first:

```powershell
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The code is formatted by hand: please do not run `cargo fmt`. Texts shown to users go through the `t!` / `tf!`
translation macros. Notes for coding agents are in [AGENTS.md](AGENTS.md).

## Credits

riri is a fork of **[WinRust](https://github.com/Lemxy/WinRust)** by Lemxy and its contributors. The taskbar, its panels,
the apps in `apps/` and the shared library are their work; riri keeps them and adds the Linux-rice parts (the Waybar
and Ink styles, the launcher, window borders, gaps and snapping). For the rest of WinRust (search, the installer,
Windows tools and more), use WinRust itself.

Colours from [Catppuccin](https://catppuccin.com), icons from [Nerd Fonts](https://www.nerdfonts.com).

## License

Dual-licensed, like WinRust, under the [Apache License 2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT), at your
option. The code taken from WinRust remains copyright of its authors.
