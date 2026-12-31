# AutoHotkey v2 - Language Deep Dive

## Control Flow

```ahk
; if / else if / else
if (x > 10) {
    DoThing()
} else if (x > 0) {
    DoOther()
} else {
    Fallback()
}

; Ternary
label := (score >= 50) ? "pass" : "fail"

; Switch (no fall-through by default)
switch key {
case "a": ActionA()
case "b", "c": ActionBC()
default: MsgBox("Unknown: " key)
}
```

## Loops

```ahk
; Count loop
Loop 5 {
    MsgBox("Iteration " A_Index)
}

; While
while (queue.Length > 0) {
    item := queue.Pop()
    Process(item)
}

; Until (do-while equivalent)
Loop {
    Sleep(1000)
    result := TryConnect()
} Until result

; For-in (Array)
fruits := ["apple", "banana", "cherry"]
for i, fruit in fruits
    ToolTip(i ": " fruit, , , i)

; For-in (Map)
ages := Map("Alice", 30, "Bob", 25)
for name, age in ages
    FileAppend(name ": " age "`n", "out.txt")

; Parse string
for word in StrSplit("one two three", " ")
    MsgBox(word)

; Files
Loop Files A_Desktop "\*.txt" {
    FileAppend(A_LoopFileName "`n", "list.txt")
}

; Subfolders only
Loop Files "D:\Projects\*", "D" {
    MsgBox("Dir: " A_LoopFileName)
}
```

## Functions In Depth

```ahk
; Default parameters
Connect(host, port := 80, tls := false) {
    ; ...
}

; ByRef - modify caller's variable
Swap(&a, &b) {
    tmp := a
    a := b
    b := tmp
}
x := 1, y := 2
Swap(&x, &y)   ; x=2, y=1

; Closures (capture outer variables)
MakeCounter(start) {
    count := start
    return () => ++count
}
inc := MakeCounter(0)
MsgBox(inc())  ; 1
MsgBox(inc())  ; 2

; Returning multiple values via Map
GetStats(arr) {
    total := 0
    for v in arr
        total += v
    return Map("sum", total, "avg", total / arr.Length, "count", arr.Length)
}
stats := GetStats([10, 20, 30])
MsgBox("avg=" stats["avg"])
```

## Object-Oriented Patterns

```ahk
class EventEmitter {
    __New() {
        this._handlers := Map()
    }
    On(event, fn) {
        if !this._handlers.Has(event)
            this._handlers[event] := []
        this._handlers[event].Push(fn)
        return this
    }
    Emit(event, data?) {
        if this._handlers.Has(event)
            for fn in this._handlers[event]
                fn(data?)
    }
}

; Inheritance
class Animal {
    __New(name) {
        this.name := name
    }
    Speak() => MsgBox(this.name " says something")
}

class Dog extends Animal {
    Speak() => MsgBox(this.name " says Woof!")
}
d := Dog("Rex")
d.Speak()
```

## COM & Windows Integration

```ahk
; Shell operations
shell := ComObject("Shell.Application")
shell.Open("D:\Projects")

; WScript.Shell - run and get output
wsh := ComObject("WScript.Shell")
exec := wsh.Exec("cmd /c dir /b C:\")
output := exec.StdOut.ReadAll()

; Internet Explorer / MSHTML automation (legacy)
ie := ComObject("InternetExplorer.Application")
ie.Visible := true
ie.Navigate("https://example.com")

; Word automation
word := ComObject("Word.Application")
word.Visible := true
doc := word.Documents.Add()
doc.Content.Text := "Hello from AHK v2"
doc.SaveAs2("D:\test.docx")
word.Quit()
```

## Window Management

```ahk
; Activate, wait, check
WinActivate("Notepad")
WinWaitActive("Notepad", , 3)   ; wait up to 3s

; Get/set properties
title := WinGetTitle("A")       ; active window
hwnd  := WinExist("Notepad")
WinMove(100, 100, 800, 600, hwnd)
WinSetAlwaysOnTop(true, hwnd)
WinMinimize(hwnd)
WinMaximize(hwnd)
WinRestore(hwnd)

; Send keystrokes to a window
WinActivate("Notepad")
Send("Hello, World!{Enter}")
Send("^s")                      ; Ctrl+S

; Control interaction (direct, no focus needed)
ControlSetText("New content", "Edit1", "Notepad")
ControlClick("Button1", "MyApp")
text := ControlGetText("Edit1", "Notepad")
```

## Clipboard

```ahk
; Read
data := A_Clipboard

; Write
A_Clipboard := "New content"
ClipWait(2)   ; wait up to 2s for clipboard to fill

; Monitor changes
OnClipboardChange(ClipChanged)
ClipChanged(type) {
    if type = 1   ; text
        ToolTip("Clipboard: " SubStr(A_Clipboard, 1, 40))
}
```

## Process & System

```ahk
; Run a process
Run "notepad.exe"
Run "cmd /c dir", "C:\", "Hide"

; Run and wait
RunWait "msiexec /i setup.msi", , "Hide"

; Environment
path := EnvGet("PATH")
EnvSet("MY_VAR", "hello")

; System info
MsgBox("PC: " A_ComputerName " | Admin: " A_IsAdmin)

; ProcessExist / ProcessClose
if ProcessExist("notepad.exe")
    ProcessClose("notepad.exe")

; Shutdown / reboot
; Shutdown(1)   ; 0=log off, 1=shut down, 2=reboot, add 4=force, 8=power down
```

## Sending Input

```ahk
; Keyboard
Send("{LCtrl down}c{LCtrl up}")   ; Ctrl+C (explicit)
Send("^c")                          ; Ctrl+C (shorthand)
Send("Hello{Enter}World{Tab}!")
Send("{F5}")
Send("{Blind}^z")                   ; Blind mode - keep current modifiers

; With delay
SendMode "Event"
SetKeyDelay(50, 50)
Send("slow typing")

; Mouse
Click(500, 300)                     ; left click at x,y
Click("Right", 500, 300)            ; right click
MouseMove(500, 300, 10)             ; move (speed 10)
MouseClickDrag("Left", 0, 0, 100, 100)
```
