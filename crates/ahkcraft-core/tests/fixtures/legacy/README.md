# Recorded behaviour of the old AutoHotkey stack

What the bridge and `autohotkey-mcp` answered on 2026-12-31, before AhkCraft absorbs them
(`docs/ABSORPTION_PLAN.md`, phase 0). Phases 1 to 3 compare against these files.

Sources, all our own work (MIT): `autohotkey-tools` at `b7a4041` (bridge, 69 scripts, macros)
and `autohotkey-mcp` at `900ef9a` (help, prompts, personas, macro tool, generator).

| File | Holds | Used in |
|---|---|---|
| `bridge_scriptlets.json` | the 69 rows of `/scriptlets` | phase 1, 2 |
| `bridge_endpoints.json` | status, headers and body of the bridge addresses | phase 2 |
| `help.json` | all 6 help levels, unknown level, topic suffix | phase 3 |
| `prompts.json` | 36 preset prompts and their categories | phase 3 |
| `personas.json` | 8 personas with system text | phase 3 |
| `mcp_prompts.json` | the 5 MCP prompts, rendered with placeholder arguments, one also without its optional argument | phase 3 |
| `macros.json` | 13 `macro_ops` calls in order, the macro file before and after, 6 special cases of the file format | phase 3 |
| `generate.json` | extraction, validation, `Persistent()` fix, file names, whole flows, refine | phase 3 |

## How they were recorded

- The live bridge was not running, so its PowerShell server was rebuilt from
  `ScriptletCOMBridge.ahk`. Only the port and the depot folder differ.
- Rows came from the real depot, read only. Run and stop used a throwaway depot with dummy scripts.
- No model was called: `generate` and `refine` flows use the canned replies stored beside them.
- `<depot>` and `<port>` replace the real folder and port. `Date` and `Server` headers are left out.
- Rows are sorted by `id`. The old bridge returns them scrambled, because its sort by `name`
  does not work on the kind of table it builds.
- Text files are shown with LF. On disk the old tools write CRLF on Windows.
- Recorded twice, with identical results. A second agent checked the first version
  against the sources; the cases added after its report were only recorded twice.

## Do not reproduce these

The recordings keep the old faults, so a test must not simply demand equality everywhere.
Steps marked `DEFECT` in `bridge_endpoints.json` are the ones to change:

1. Any web page may read answers and start or stop scripts.
2. `running` is always `false`, even while scripts run. The generated PowerShell compares with
   the literal text `$scriptPath`.
3. Stopping `zzfix_notes` also stopped `my_zzfix_notes`.
4. A script in a subfolder is listed but cannot be started by name.
5. Every answer that arrives has status 200, errors and unknown addresses included.
6. Non-ASCII descriptions of files without a BOM come back garbled. None of the 69 real rows is affected.
7. `/exit` drops the connection instead of answering.
8. The name in `/stop/` is a regular expression: `/stop/.` would stop every AutoHotkey script.
9. `/dashboard` never answers when its file is missing.

`/restart` was not called: it writes a flag file that a running bridge would act on.
