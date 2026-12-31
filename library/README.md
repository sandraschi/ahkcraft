# AhkCraft script library

The AutoHotkey v2 scripts that AhkCraft lists, lints and runs. Imported on 2026-12-31 from
`autohotkey-tools` at `ef92d9e`, with em dashes replaced by hyphens; the history before that is in that repo.

| Folder | Holds |
|---|---|
| `scriptlets/` | the 69 scripts and `metadata.json`, the catalog |
| `scriptlets/lib/` | code the scripts include, not listed as scripts |
| `scriptlets/ai_generated/` | drafts, reviewed before they are promoted |
| `sop/macros.md` | the `//name` macros of `macro_expander.ahk` |
| `docs/` | texts shown by `help_system_pro.ahk` and `security_guide_pro.ahk` |

The inner layout is fixed: scripts reach for `..\sop` and `..\docs`.

Scripts, texts and the catalog are built into the program (`crates/ahkcraft-core/build.rs`).
Drafts, logs and settings are not. Origin and licence of third-party code: `ATTRIBUTION.md`.
