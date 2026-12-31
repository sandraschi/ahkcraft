# AutoHotkey v2 - Scriptlet Authoring Guide

## Script Header Convention

Every script in the library must have a metadata header block. AhkCraft reads these fields
for the list and the details.

```ahk
; @name: Quick Notes
; @description: Floating sticky-note window, Ctrl+Alt+N to toggle
; @version: 1.0.0
; @category: productivity
; @hotkeys: Ctrl+Alt+N
#Requires AutoHotkey v2.0+
#SingleInstance Force
```

**Required fields:** `@name`, `@description`, `@category`
**Recommended:** `@version`, `@hotkeys`
**Categories:** `hotkeys` `gui` `clipboard` `files` `windows` `strings`
`system` `productivity` `games` `testing` `network` `ai_generated` `general`

## Boilerplate Template

```ahk
; @name: My Scriptlet
; @description: One-sentence description of what it does
; @version: 1.0.0
; @category: productivity
; @hotkeys: Ctrl+Alt+X
#Requires AutoHotkey v2.0+
#SingleInstance Force
Persistent()

; Error handler - always include
OnError(LogErrors)

; -- Main ----------------------------------------------------------------------

Hotkey("^!x", MainAction)

MainAction(*) {
    try {
        ; your code here
        TrayTip("Done!", A_ScriptName, "1")
    } catch as e {
        LogErrors(e)
    }
}

; -- Error logging -------------------------------------------------------------

LogErrors(e, *) {
    logDir := A_ScriptDir "\logs"
    if !DirExist(logDir)
        DirCreate(logDir)
    FileAppend(
        "[" FormatTime(A_Now, "yyyy-MM-dd HH:mm:ss") "] "
        e.Message " @ " e.File ":" e.Line "`n",
        logDir "\" A_ScriptName ".log"
    )
    return 1   ; suppress error dialog
}
```

## GUI Scriptlets

For scripts that show a window:

```ahk
; @name: Clipboard Transformer
; @description: Transform clipboard text (upper/lower/title case)
; @version: 1.0.0
; @category: clipboard
; @hotkeys: Ctrl+Alt+T
#Requires AutoHotkey v2.0+
#SingleInstance Force
Persistent()

OnError(LogErrors)

global gGui := ""

Hotkey("^!t", ToggleGui)

ToggleGui(*) {
    if IsObject(gGui) && gGui.Hwnd {
        if WinExist("ahk_id " gGui.Hwnd)
            gGui.Hide()
        else
            gGui.Show()
        return
    }
    BuildGui()
}

BuildGui() {
    global gGui
    gGui := Gui("+AlwaysOnTop", "Clipboard Transformer")
    gGui.SetFont("s10", "Segoe UI")
    gGui.Add("Text", "w200", "Transform clipboard:")
    gGui.Add("Button", "w90", "UPPER").OnEvent("Click", (*) => Transform("upper"))
    gGui.Add("Button", "xp+95 w90", "lower").OnEvent("Click", (*) => Transform("lower"))
    gGui.Add("Button", "x10 w90", "Title Case").OnEvent("Click", (*) => Transform("title"))
    gGui.OnEvent("Close", (*) => gGui.Hide())
    gGui.OnEvent("Escape", (*) => gGui.Hide())
    gGui.Show("w210")
}

Transform(mode) {
    text := A_Clipboard
    result := mode = "upper" ? StrUpper(text)
            : mode = "lower" ? StrLower(text)
            : StrTitle(text)
    A_Clipboard := result
    TrayTip("Transformed!", "Clipboard", "1")
}

LogErrors(e, *) {
    FileAppend("[" FormatTime(A_Now) "] " e.Message "`n", A_ScriptDir "\errors.log")
    return 1
}
```

## Hotkey-Only Scriptlets

For scripts with no GUI - keep them lean:

```ahk
; @name: Window Snap Left
; @description: Snap active window to left half of screen
; @version: 1.0.0
; @category: windows
; @hotkeys: Win+Left (supplements built-in with monitor awareness)
#Requires AutoHotkey v2.0+
#SingleInstance Force
Persistent()

OnError(LogErrors)

Hotkey("#Left", SnapLeft)

SnapLeft(*) {
    hwnd := WinExist("A")
    mon  := MonitorGet(MonitorGetPrimary())
    ; use SysGet for work area (excludes taskbar)
    MonitorGetWorkArea(MonitorGetPrimary(), &left, &top, &right, &bottom)
    w := (right - left) // 2
    h := bottom - top
    WinMove(left, top, w, h, hwnd)
}

LogErrors(e, *) {
    FileAppend("[" FormatTime(A_Now) "] " e.Message "`n", A_ScriptDir "\errors.log")
    return 1
}
```

## Escape Hatch Pattern (Games / Loops)

Any script with a long-running loop must have an escape hatch:

```ahk
Hotkey("F9", (*) => ExitApp())    ; emergency stop
Hotkey("F10", (*) => Pause(-1))   ; pause/resume
```

## ai_generated/ Sandbox

Scripts written by `ahk_dev_ops` `generate` land in `scriptlets/ai_generated/`.

**Before using:**
1. Read the source - look for unexpected `Run`, `Send`, `FileDelete`
2. Check `@category` and hotkeys don't conflict with system shortcuts
3. Test in a VM or sandbox session if in doubt
4. Promote to `scriptlets/` only after review

The depot's `ai_generated/README.md` summarises the review process.

## Common Mistakes

| Mistake | Correct |
|---------|---------|
| Only `Hotkey()` calls and nothing else that keeps the script running. The AutoHotkey manual says a hotkey is enough, but one script of this library still ended after about 51 seconds, without an error | Add `Persistent()` right after `#SingleInstance Force` in every script that registers a dynamic `Hotkey()` and doesn't already show a `Gui` or run a `SetTimer` |
| `^!c::` with `return` at the end (v1) | `^!c:: { ... }` or `Hotkey("^!c", MyFn)` |
| `MsgBox, 0, Title, msg, 10` (v1) | `MsgBox("msg", "Title", "T10")` |
| `gui.Add` without gui object | `myGui := Gui(); myGui.Add(...)` |
| `StrReplace` as command | `s := StrReplace(s, "a", "b")` |
| Bare `python` in `Run` | `Run "cmd /c python script.py"` with full path |
| `Loop, 10` (v1 syntax) | `Loop 10` |
| `%var%` dereferencing | Bare `var` in expressions |
| `OutputVar` as first param | Most built-in functions return the value; some fill variables given with `&`, like `MonitorGetWorkArea` |

## Performance Tips

- Use `SetTimer` for polling, not busy `Loop`
- Prefer `ControlClick`/`ControlSend` over `Send` when target window known
- Use `Critical` sparingly (blocks all messages)
- `Sleep(0)` yields to other scripts without sleeping
- For file I/O in loops, open once and close after: `FileOpen` -> loop -> `Close()`
