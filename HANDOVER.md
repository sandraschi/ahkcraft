# AhkCraft HANDOVER

Updated: 2026-12-06 (Cursor, docs aligned to pure Rust PRD)

## Done

- T1: catalog, bridge run/stop, `ensure_bridge` on Run.
- T2 / **T3R-a:** Rust linter in `lint_engine.rs` + vendored `rules/v1_to_v2.json` (no Python lint).
- T3 (interim): stdio MCP, `scriptlet_ops`, `ahk_dev_ops`; generate/help via Python bridges — **replace in T3R-b**.

## Next (priority)

- **T3R-b:** Rust help + generate; delete `python_bridge.rs` and `scripts/ahk-*-bridge.py`.
- **T3R-c:** Fleet MCP points at `ahkcraft-mcp` only.
- T4: hotkey list, category filter, open bridge dashboard menu.

## Verify

```powershell
just ci
cargo run -p ahkcraft-mcp -- scriptlet-ops list
cargo run -p ahkcraft-mcp -- --automation-read-root D:\Dev\repos\autohotkey-tools --automation-write-root D:\Dev\repos\autohotkey-tools --mcp
```

## Not done

- Save editor edits back to depot (editor is read/edit in memory only).
- T3R (policy: no Python in shipped binaries).
- GitHub remote.

## Constraints

- Client of 10764 only. Quit never calls `/exit`.
- PRD: `mcp-central-docs/projects/ahkcraft/PRD.md`