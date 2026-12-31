# Development

## Checks

```powershell
just ci      # format, lints, tests, assets, layers, wasm, licences
just gates   # texts, documents, translations, command list
just smoke   # start check without a window
```

`just gates` needs the `mcp-central-docs` repository beside this one. CI does not run it.

## Work on the bridge

Port 10764 may be in daily use. Set another one first:

```powershell
$env:AHKCRAFT_BRIDGE_URL = 'http://127.0.0.1:10799'
```

Do not check scripts with `AutoHotkey64.exe /validate` alone: it opens error windows. Use `ahkcraft-mcp lint`.

## Add a tool

1. Schema and call in `crates/ahkcraft-core/src/tools.rs`; list it in `reads_only` if it changes nothing. The window's chat asks before every other call.
2. A row in `docs/commands.md`, `docs/TOOLS.md` and `i18n/en.tsv`.
3. New window texts go through `tr` or `trf`, with a German row in `i18n/de.tsv`.

## Release

1. Set the version in `Cargo.toml`, write `CHANGELOG.md` and `CHANGELOG_LATEST.md`, commit.
2. `scripts\release.ps1` runs the checks and puts all files into `dist\`. It publishes only with `-Publish`.
3. Try the files on a clean Windows (Windows Sandbox) and write the result into `BUILD_LOG.md`.

`.cargo/config.toml` builds the C runtime into the programs. Without it they do not start on a fresh Windows. Check: the released programs must not contain the text `VCRUNTIME140.dll`.

## Dependencies

- The craft-libs crates come from storytold/craft-libs at one `rev`.
- `craft-biz` and `craft-biz-ui` come from `sandraschi/craft-biz`, tag `v0.3.13`, and bring `craft-ai-ui` from `sandraschi/aicraft`. This departs from rule 10 in `AGENTS.md` (git dependencies only from storytold, all craft-libs crates at one `rev`): the shell pins its own `rev`. Reason: it gives the window the same menus, help, palette, chat and settings as its sibling apps, and an own copy would be about 14,500 lines to maintain. `deny.toml` allows exactly these two sources.
