# riri: notes for coding agents

riri is WinRust's taskbar (`topbar/`) on its own, with four of WinRust's apps (`apps/`: rtaskmgr-win32, rs-du,
rust-explorer, rust-settings) and the library they share (`common/`). User docs: `README.md`.

- Check every change: `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.
- Do not run `cargo fmt`: the code is hand-formatted (`rustfmt.toml` disables it). Match the lines around yours.
- Never start `topbar.exe` without a person asking: it hides the Windows taskbar.
- The apps are copied from WinRust's `plugins/` as they were; `apps/rust-explorer/AGENTS.md` maps the file manager. riri
  installs nothing: the bar finds them next to itself (`common::beside_me`).
- `.github/workflows/build.yml` runs clippy, the tests and the release build, then makes the installer from
  `installer/riri.iss` (Inno Setup); a `v*` tag publishes it as a GitHub release. A new exe in the release must be added
  to the installer's `[Files]`.
- `topbar/AGENTS.md` maps the bar's modules. It was written for WinRust: its scripts and installer are not here.
- User-visible texts go through `t!` / `tf!`; unit tests see Russian texts (`lang!()` / `en!()`).
