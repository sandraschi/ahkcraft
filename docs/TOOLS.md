# Tools

`ahkcraft-mcp commands` prints the exact schemas. Window, chat and agents use the same tools. A failure has `"success": false` and an `error`.

## Agent tools (MCP)

Start the server with `ahkcraft-mcp --mcp --automation-read-root <folder> --automation-write-root <folder>`. It refuses to start without both folders.

### ahkcraft_status

No arguments. Version, library folder, number of scripts, bridge state and address, path of AutoHotkey.

### scriptlet_ops

| `operation` | Needs | Result |
|---|---|---|
| `list` | | All scripts with name, category, hotkeys, description |
| `run` | `script_id` | Starts it through the bridge. This is real code: it can press keys. |
| `stop` | `script_id` | Stops exactly this script |
| `list_running` | | Scripts that run now |
| `get_source` | `script_id` | The text; needs the read folder |
| `get_metadata` | `script_id` | Header fields; needs the read folder |
| `save` | `script_id`, `source` | Replaces a script that exists. The previous text stays as `.ahk.bak`. Needs the write folder. |
| `promote` | `script_id`; optional `category`, `hotkeys`, `tags`, `priority`, `force` | Enters the script in `metadata.json` if the check passes, and moves it out of `ai_generated`. `force` ignores the check and replaces a script of the same name, whose text stays as `.ahk.bak`. Needs both folders. |

```json
{ "name": "scriptlet_ops", "arguments": { "operation": "get_source", "script_id": "quick_notes" } }
```

### ahk_lint

`script_id` checks one script, `source` checks a text, neither checks the whole library. Nothing is run. The result has `label`, `files_with_issues` and `findings` with `path`, `line`, `rule`, `severity`, `message`.

### ahk_bridge

`operation`: `status`, `start` or `stop`. Scripts keep running when the bridge stops.

### ahk_dev_ops

| Operation | Arguments | Result |
|---|---|---|
| `generate` | `prompt`; optional `filename` | A language model on this PC writes a script. It goes to `scriptlets/ai_generated/` and is not run. If a script of that name exists, the draft gets a number, so read its name in `script_id`. Needs the write folder. The model is set in [CONFIGURATION.md](CONFIGURATION.md). |
| `help`, `show_help` | optional `level`, `topic` | Texts about AutoHotkey v2. Levels: `quick`, `reference`, `language`, `usage`, `tools`, `mcp_server`. `topic` picks the sections with that word in the heading. |

## Command line

| Command | Does |
|---|---|
| `ahkcraft-mcp status` | Library, number of scripts, bridge |
| `ahkcraft-mcp list` | All scripts |
| `ahkcraft-mcp run ID`, `stop ID` | Start or stop a script |
| `ahkcraft-mcp lint ID`, `lint-tree` | Check one script or all |
| `ahkcraft-mcp library` | Folder in use; unpacks or updates the built-in library and names scripts it left alone |
| `ahkcraft-mcp bridge start`, `stop`, `serve` | The bridge |
| `ahkcraft-mcp commands` | The agent tools as JSON |
| `ahkcraft-mcp scriptlet-ops OP [ID]` | One operation of `scriptlet_ops`; `save` reads the new text from standard input. A failure exits with 1. |
| `ahkcraft-mcp dev-ops generate PROMPT [NAME]` | New script from a description |
| `ahkcraft-mcp dev-ops help [LEVEL] [TOPIC]` | Help for writing scripts |
