# docs — index

Open only the file that answers your question.

| File | Answers |
| :--- | :--- |
| `SPEC.md` | What exactly was built, and what was deliberately rejected as over-engineering? |
| `ROADMAP.md` | In what order was it built, and what proves each step is done? |
| `CHANGES.md` | What did the user ask for, in their own words, and what changed as a result? |
| `LOG.md` | Which checks are automated, and which still need a human eyeball? |

## Current state (v0.1.5)

- Turkish/English language support, selectable in Settings, default `Auto` (follows Windows).
- Taskbar pill can be hidden entirely; tray icon, menu and tooltip always remain.
- Tray right-click menu has a "Show pill in taskbar" entry with a native check mark.
- Gates: `cargo check --all-targets` warning-free, `cargo test` 35 passed / 0 failed.

## Still manual (not machine-verified)

- Turkish glyphs `ç ğ ı İ ö ş ü` rendering in the compiled exe (native GDI+, not a browser).
- No English visible while in Turkish mode.
- Longest Turkish forecast header not clipping at the default graph width.