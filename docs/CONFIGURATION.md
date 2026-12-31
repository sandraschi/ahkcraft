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

## Language model for new scripts

New scripts from a description need Ollama, LM Studio or another program with an OpenAI-compatible address on this PC. The window's chat has its own model, set in the window.

| Variable | Default | Effect |
|---|---|---|
| `AHKCRAFT_LLM_BASE_URL` | `http://127.0.0.1:11434/v1` (Ollama) | Address of the model. Only this PC is accepted. LM Studio: `http://127.0.0.1:1234/v1`. |
| `AHKCRAFT_LLM_MODEL` | `gemma4:12b` | Name of the model |
| `AHKCRAFT_LLM_TIMEOUT` | `120` | Seconds to wait for an answer |
| `AHKCRAFT_LLM_API_KEY` | none | Only if your local program asks for a key |

The older names `AUTOHOTKEY_LLM_...` work too. Ollama models whose name ends in `:cloud` run on the internet and see your description.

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
