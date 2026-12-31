# COM Bridge Architecture

The COM bridge lets our HTML launcher talk to AutoHotkey scriptlets. It removes guesswork and keeps a single source of truth for script status.

## Data Flow

```
Browser (dashboard)
      │  fetch /run/scriptlet
      ▼
AhkCraft bridge (127.0.0.1:10764)
      │  AutoHotkey64.exe "<script>"
      ▼
AutoHotkey Scriptlet (logs + GUI + hotkeys)
```

## Bridge Responsibilities

- Serve `/run`, `/stop`, `/status`, and `/dashboard` on **`http://127.0.0.1:10764`** (fleet port 10764). If another program has the port, the bridge names it and leaves it alone.  
- Answer this PC and its own dashboard only, never another web site.  
- Start only scripts of the library, and stop exactly the script named.  
- Keep running when the AhkCraft window is closed. `ahkcraft-mcp bridge stop` ends it; scripts keep running.

## Scriptlet Contracts

Every scriptlet must:

1. Include structured metadata in the header (name, version, description, hotkeys).  
2. Register `OnError(LogError)` and send failures to `scriptlets\logs\<script>.log`.  
3. Avoid blocking dialogs - use timed `MsgBox` or custom tooltips/status bars.  
4. Provide an F9 escape hatch for loops or game timers.  
5. Clean up timers, GUI handles, and temp files during shutdown.

## Harness Expectations

- Statistics are recomputed after each run; stale counts are rejected.  
- Warning popups are suppressed; `WarnOptions` default to `All,Off`.  
- Scripts that spawn popups without timeouts fail the run.  
- Logs are parsed for "local variable has not been assigned" errors and similar v2 issues.

## Debug Tips

- If the bridge says "script path first", confirm argument ordering in PowerShell.  
- Harness timeout errors usually mean the script never returned - add graceful exits.  
- When AutoHotkey logs complain about missing callbacks, sweep the repo for identical patterns and fix them all in one pass.

Use the bridge topic whenever you need to remember the launch pipeline or the forced command-line switches the harness applies.


