# riri: notes for coding agents

riri is WinRust's taskbar (`topbar/`) on its own, with the library it shares (`common/`). User docs: `README.md`.

- Check every change: `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.
- Do not run `cargo fmt`: the code is hand-formatted (`rustfmt.toml` disables it). Match the lines around yours.
- Never start `topbar.exe` without a person asking: it hides the Windows taskbar.
- `topbar/AGENTS.md` maps the bar's modules. It was written for WinRust: its scripts and installer are not here.
- User-visible texts go through `t!` / `tf!`; unit tests see Russian texts (`lang!()` / `en!()`).
