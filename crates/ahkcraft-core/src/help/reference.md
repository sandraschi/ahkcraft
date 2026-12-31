# AutoHotkey v2 - Language Reference

## Directives

```ahk
#Requires AutoHotkey v2.0+     ; mandatory - reject v1 runtime
#SingleInstance Force           ; replace prior instance on re-run
#Include relative\path.ahk     ; include another file
#Warn All, Off                  ; suppress specific warning classes
```

## Variables & Types

```ahk
x := 42                 ; integer
y := 3.14               ; float
s := "hello"            ; string
arr := [1, 2, 3]        ; Array (1-based index)
m := Map("a", 1, "b", 2); Map
obj := {x: 10, y: 20}  ; plain Object
```

Arrays and Maps are objects - methods like `arr.Push(4)`, `arr.Length`,
`m.Has("a")`, `m.Delete("b")`, `m.Count`.

## Functions

```ahk
; Basic
Greet(name, greeting := "Hello") {
    return greeting " " name
}

; Variadic
Sum(nums*) {
    total := 0
    for n in nums
        total += n
    return total
}

; Fat-arrow (single expression)
Double := (x) => x * 2
```

## Classes

```ahk
class Counter {
    static instances := 0
    __New(start := 0) {
        this.count := start
        Counter.instances++
    }
    Increment(by := 1) {
        this.count += by
        return this
    }
    __Delete() {
        ; destructor
    }
}

c := Counter(10)
c.Increment().Increment(5)
MsgBox(c.count)  ; 16
```

## Hotkeys

```ahk
; Named function - supports try/catch, complex logic
Hotkey("^!c", CopyPath)
CopyPath(*) {
    try {
        A_Clipboard := WinGetTitle("A")
        TrayTip("Copied!", "AHK", "1")
    } catch as e {
        MsgBox("Error: " e.Message)
    }
}

; Inline lambda - only for very short actions
Hotkey("^!r", (*) => Reload())

; Suspend all hotkeys. "S" keeps this one working, to switch them on again
Hotkey("^!s", (*) => Suspend(), "S")
```

## Hotstrings

```ahk
; Basic replacement
:*:btw::by the way

; With options: * no end character needed, ? also inside words, C case-sensitive
:*?C:HTML::HyperText Markup Language
```

## GUI

```ahk
MyGui := Gui("+Resize", "My App")
MyGui.SetFont("s10", "Segoe UI")

edit := MyGui.Add("Edit", "w300 h150 vUserText")
btn  := MyGui.Add("Button", "w100 Default", "Submit")

btn.OnEvent("Click", Submit)
MyGui.OnEvent("Close", (*) => MyGui.Hide())
MyGui.OnEvent("Escape", (*) => MyGui.Hide())
MyGui.Show()

Submit(*) {
    saved := MyGui.Submit(false)   ; false = keep GUI open
    MsgBox("You typed: " saved.UserText)
}
```

**Common controls:** `Text`, `Edit`, `Button`, `Checkbox`, `Radio`,
`DropDownList`, `ListBox`, `ListView`, `TreeView`, `StatusBar`,
`Progress`, `Slider`, `Tab3`, `GroupBox`, `Picture`.

## Strings

```ahk
StrLen(s)                    ; length
SubStr(s, 2, 4)              ; position 2, 4 chars
StrReplace(s, "old", "new")  ; replace all
InStr(s, "find")             ; 0 if not found
StrUpper(s) / StrLower(s)
Trim(s) / LTrim(s) / RTrim(s)
StrSplit("a,b,c", ",")       ; returns Array

; Format (like printf)
s := Format("{1} has {:d} items ({:.2f}%)", name, n, pct)

; RegEx
if RegExMatch(s, "(\d+)", &m)
    MsgBox("Found: " m[1])
s2 := RegExReplace(s, "\s+", "_")
```

## Files & Folders

```ahk
; Read entire file
content := FileRead("D:\data.txt", "UTF-8")

; Write
fh := FileOpen("out.txt", "w", "UTF-8")
fh.Write("Hello`n")
fh.Close()

; Append
FileAppend("line`n", "log.txt")

; Delete / Move / Copy
FileDelete("old.txt")
FileMove("a.txt", "b.txt", true)   ; true = overwrite
FileCopy("src.txt", "dst.txt", true)

; Folder dialog
chosen := DirSelect("*" A_MyDocuments, 3, "Pick a folder")

; Loop files
Loop Files "D:\scripts\*.ahk", "R" {  ; R = recursive
    MsgBox(A_LoopFilePath)
}
```

## Timers

```ahk
SetTimer(CheckClip, 2000)      ; repeat every 2s
SetTimer(CheckClip, -1000)     ; fire once after 1s
SetTimer(CheckClip, 0)         ; disable

CheckClip() {
    static last := ""
    if A_Clipboard != last {
        last := A_Clipboard
        TrayTip("Clipboard changed", "AHK")
    }
}
```

## Error Handling

```ahk
OnError(GlobalHandler)

GlobalHandler(e, *) {
    FileAppend("[" FormatTime(A_Now) "] " e.Message " @ " e.File ":" e.Line "`n",
               A_ScriptDir "\errors.log")
    return 1   ; return 1 = suppress default error dialog
}

; Local try/catch
try {
    result := DoRiskyThing()
} catch OSError as e {
    MsgBox("OS error " e.Number ": " e.Message)
} catch as e {
    MsgBox("Error: " e.Message)
} finally {
    Cleanup()
}
```

## Built-in Variables (Selected)

| Variable | Value |
|----------|-------|
| `A_ScriptDir` | Directory of the running script |
| `A_ScriptName` | Filename of the running script |
| `A_AppData` | `%APPDATA%` |
| `A_Desktop` | User desktop path |
| `A_MyDocuments` | My Documents path |
| `A_Temp` | Temp directory |
| `A_Now` | Current datetime `YYYYMMDDHHmmss` |
| `A_TickCount` | Milliseconds since boot |
| `A_Clipboard` | Current clipboard text |
| `A_Index` | Current Loop iteration (1-based) |
| `A_AhkPath` | Path to AutoHotkey executable |
| `A_IsAdmin` | 1 if running as administrator |
| `A_ComputerName` | Machine name |
| `A_UserName` | Windows username |
