# Configuration

Everything works without settings.

## Environment variables

| Variable | Default | Effect |
|---|---|---|
| `AHKCRAFT_DEPOT` | see [ARCHITECTURE.md](ARCHITECTURE.md) | Folder of the script library. It must contain `scriptlets`. |
| `AHKCRAFT_BRIDGE_URL` | `http://127.0.0.1:10764` | Address of the bridge. `http://127.0.0.1:<port>` moves it to another port. The older name `AUTOHOTKEY_BRIDGE_URL` works too. |
| `AUTOHOTKEY_EXE` | AutoHotkey v2 in Program Files | Path of `AutoHotkey64.exe`. `AHK_PATH` works too. |
| `AHK_FLEET_ROOT` | the folders above the script | Where the iPad strip looks for neighbouring repositories |
| `LOOKCRAFT_CLI` | the folders above the script | Path of `lookcraft-cli.exe` for the LookCraft search script |

Until plan step T3R-b is done, `generate` and `help` of `ahk_dev_ops` also read `AUTOHOTKEY_MCP_ROOT`, the folder of the old Python program.

## Window

Colours, language, zoom and the chat model are set in the window and kept in `%LOCALAPPDATA%\ahkcraft\ui.json`. Without that file the window starts dark and in English.

| Option | Effect |
|---|---|
| `--welcome` | Show the welcome screen even if it is switched off |
| `--view 0`, `1`, `2` | Start on Library, Checks or Setup |
| `--select <script>` | Open a script |
| `--lang en`, `--lang de` | Language for this start |
| `--light`, `--dark` | Colours for this start |
| `--smoke` | Check menus, tools and help without a window, then exit |
| `--screenshot <file.png>`, `--size 1200x800` | Save a picture, then exit |

A start with `--view`, `--select`, `--open-help`, `--smoke` or `--screenshot` does not show the welcome screen unless `--welcome` is given.
