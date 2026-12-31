#Requires AutoHotkey v2.0
#SingleInstance Force
#Warn All, OutputDebug  ; never as a popup
Persistent()
#Include %A_ScriptDir%\lib\ScriptletErrorHandler.ahk
#Include %A_ScriptDir%\lib\GdipHelper.ahk
OnError(LogError)

; ==============================================================================
; Screen Pranks
; @name: Screen Pranks
; @version: 1.0.0
; @description: Three old favorites: a boss key that hides everything behind a dull spreadsheet, a fake blue screen, and ants that walk over the screen.
; @description: Nothing is typed, clicked or closed. The same key ends the boss key and the ants; any key or click ends the blue screen.
; @category: fun
; @author: Sandra
; @hotkeys: ^!z, ^!+w, ^!+a
; @enabled: true
; @priority: 90
; @tag: pranks, fun, boss-key, bluescreen, ants
; @dependencies:
; ==============================================================================

KEY_BOSS := "^!z"    ; Ctrl+Alt+Z - boss key, again to go back
KEY_BLUE := "^!+w"   ; Ctrl+Alt+Shift+W - fake blue screen
KEY_ANTS := "^!+a"   ; Ctrl+Alt+Shift+A - ants, again to send them away

Hotkey(KEY_BOSS, (*) => BossKey.Toggle())
Hotkey(KEY_BLUE, (*) => BlueScreen.Start())
Hotkey(KEY_ANTS, (*) => Ants.Toggle())

A_TrayMenu.Insert("1&", "Boss key`tCtrl+Alt+Z", (*) => BossKey.Toggle())
A_TrayMenu.Insert("2&", "Blue screen`tCtrl+Alt+Shift+W", (*) => BlueScreen.Start())
A_TrayMenu.Insert("3&", "Ants`tCtrl+Alt+Shift+A", (*) => Ants.Toggle())
A_TrayMenu.Insert("4&")

OnExit((*) => (BossKey.Stop(), BlueScreen.Stop(), Ants.Stop(), 0))
TrayTip("Ctrl+Alt+Z boss key`nCtrl+Alt+Shift+W blue screen`nCtrl+Alt+Shift+A ants", "Screen Pranks")

; ==============================================================================
; Boss key: a spreadsheet on every monitor, and no sound.
; ==============================================================================
class BossKey {
    static sheets := []
    static before := 0
    static muted := false

    static Toggle() {
        if (BossKey.sheets.Length) {
            BossKey.Stop()
        } else {
            BossKey.Start()
        }
    }

    static Start() {
        BossKey.before := WinExist("A")
        try {
            if (!SoundGetMute()) {
                SoundSetMute(true)
                BossKey.muted := true
            }
        }
        Loop MonitorGetCount() {
            MonitorGetWorkArea(A_Index, &left, &top, &right, &bottom)
            BossKey.sheets.Push(BossKey.Sheet(left, top, right - left, bottom - top))
        }
        WinActivate(BossKey.sheets[MonitorGetPrimary()].Hwnd)
    }

    static Stop() {
        if (!BossKey.sheets.Length) {
            return
        }
        for sheet in BossKey.sheets {
            sheet.Destroy()
        }
        BossKey.sheets := []
        if (BossKey.muted) {
            try SoundSetMute(false)
            BossKey.muted := false
        }
        try WinActivate(BossKey.before)
    }

    static Sheet(x, y, w, h) {
        sheet := Gui("+AlwaysOnTop -DPIScale", "Budget plan, department 4 (draft 7)")
        sheet.SetFont("s10", "Calibri")
        sheet.MarginX := 0
        sheet.MarginY := 0
        months := ["Jan", "Feb", "Mar", "Apr", "May", "Jun"]
        list := sheet.Add("ListView", "x0 y0 w" w " h" h " Grid NoSort", ["", "Item", months*])
        list.InsertCol(9, "Right", "Total")
        items := ["Office supplies", "Printer toner", "Printer paper, A4", "Travel, domestic", "Travel, abroad"
            , "Training", "Phone and mobile", "Postage", "Cleaning", "Coffee machine, lease", "Coffee machine, repair"
            , "Software licenses", "Room rent", "Insurance", "Archive boxes", "Plants, office", "Miscellaneous"]
        sums := [0, 0, 0, 0, 0, 0, 0]
        for item in items {
            cells := []
            total := 0
            Loop 6 {
                amount := Random(40, 2400)
                cells.Push(Format("{:d}.00", amount))
                total += amount
                sums[A_Index] += amount
            }
            sums[7] += total
            list.Add(, A_Index, item, cells*)
            list.Modify(A_Index, "Col9", Format("{:d}.00", total))
        }
        cells := []
        for amount in sums {
            cells.Push(Format("{:d}.00", amount))
        }
        list.Add(, items.Length + 1)
        list.Add(, items.Length + 2, "Total", cells*)
        Loop 40 {
            list.Add(, items.Length + 2 + A_Index)
        }
        list.ModifyCol(1, w // 25)
        list.ModifyCol(2, w // 5)
        Loop 7 {
            list.ModifyCol(A_Index + 2, w // 11 " Right")
        }
        sheet.OnEvent("Close", (*) => BossKey.Stop())
        ; A document icon instead of the one of AutoHotkey (WM_SETICON, small and large).
        try {
            icon := LoadPicture("shell32.dll", "Icon2", &type)
            SendMessage(0x80, 0, icon, , sheet)
            SendMessage(0x80, 1, icon, , sheet)
        }
        sheet.Show("NA x" x " y" y " w" w " h" h)
        ; The frame has an invisible margin left, right and below. Move it off the edge.
        margin := SysGet(32) + SysGet(92)
        WinMove(x - margin, y, w + 2 * margin, h + margin, sheet.Hwnd)
        return sheet
    }
}

; ==============================================================================
; Blue screen on every monitor. Any key or click ends it, else it ends by itself.
; ==============================================================================
class BlueScreen {
    static screens := []
    static status := 0
    static percent := 0
    static since := 0
    static before := 0
    static tick := ObjBindMethod(BlueScreen, "Step")
    static listener := ObjBindMethod(BlueScreen, "OnInput")
    static messages := [0x100, 0x104, 0x201, 0x204]  ; key, Alt + key, left and right button

    static Start() {
        if (BlueScreen.screens.Length) {
            return
        }
        BlueScreen.before := WinExist("A")
        BlueScreen.percent := 0
        BlueScreen.since := A_TickCount
        primary := MonitorGetPrimary()
        Loop MonitorGetCount() {
            MonitorGet(A_Index, &left, &top, &right, &bottom)
            w := right - left
            h := bottom - top
            screen := Gui("+AlwaysOnTop -Caption +ToolWindow -DPIScale", "Screen Pranks")
            screen.BackColor := "0A5FB4"
            if (A_Index = primary) {
                px := h * 72 // (A_ScreenDPI * 30)  ; font size: a thirtieth of the screen's height
                margin := w // 9
                screen.SetFont("cFFFFFF s" px * 4, "Consolas")
                screen.Add("Text", "x" margin " y" h // 6, "x_x")
                screen.SetFont("s" px, "Segoe UI")
                screen.Add("Text", "x" margin " y+" h // 25 " w" w * 2 // 3
                    , "This computer has stopped because of a problem it cannot solve. It is collecting details about the error and will then start again.")
                BlueScreen.status := screen.Add("Text", "x" margin " y+" h // 25 " w" w // 2, "0% collected")
                screen.SetFont("s" Max(8, px // 2))
                screen.Add("Text", "x" margin " y+" h // 12 " w" w // 2
                    , "If you call for help, give this code:`nCOFFEE_LEVEL_TOO_LOW (0x0000C0FE)")
            }
            screen.Show("NA x" left " y" top " w" w " h" h)
            BlueScreen.screens.Push(screen)
        }
        WinActivate(BlueScreen.screens[primary].Hwnd)
        for msg in BlueScreen.messages {
            OnMessage(msg, BlueScreen.listener)
        }
        SetTimer(BlueScreen.tick, 700)
    }

    static Step() {
        BlueScreen.percent += Random(0, 5)
        if (BlueScreen.percent > 100) {
            BlueScreen.Stop()
            return
        }
        BlueScreen.status.Text := BlueScreen.percent "% collected"
    }

    static OnInput(wParam, lParam, msg, hwnd) {
        ; The keys that started it may still be held down.
        if (A_TickCount - BlueScreen.since < 800) {
            return 0
        }
        for screen in BlueScreen.screens {
            if (hwnd = screen.Hwnd || DllCall("GetParent", "Ptr", hwnd, "Ptr") = screen.Hwnd) {
                SetTimer(() => BlueScreen.Stop(), -1)
                return 0
            }
        }
    }

    static Stop() {
        if (!BlueScreen.screens.Length) {
            return
        }
        SetTimer(BlueScreen.tick, 0)
        for msg in BlueScreen.messages {
            OnMessage(msg, BlueScreen.listener, 0)
        }
        for screen in BlueScreen.screens {
            screen.Destroy()
        }
        BlueScreen.screens := []
        try WinActivate(BlueScreen.before)
    }
}

; ==============================================================================
; Ants. Each is a small window that lets clicks and keys through to what is below.
; ==============================================================================
class Ants {
    static COUNT := 18
    static MINUTES := 5   ; then they leave by themselves
    static SIZE := 64
    static all := []
    static until := 0
    static hdc := 0
    static hbm := 0
    static old := 0
    static gfx := 0
    static brush := 0
    static pen := 0
    static tick := ObjBindMethod(Ants, "Step")

    static Toggle() {
        if (Ants.all.Length) {
            Ants.Stop()
        } else {
            Ants.Start()
        }
    }

    static Start() {
        Ants.OpenCanvas()
        Ants.until := A_TickCount + Ants.MINUTES * 60000
        left := SysGet(76), top := SysGet(77), width := SysGet(78), height := SysGet(79)
        Loop Ants.COUNT {
            ; layered, clicks go through, never takes the focus
            win := Gui("+AlwaysOnTop -Caption +ToolWindow +E0x80000 +E0x20 +E0x08000000 -DPIScale", "Screen Pranks")
            win.Show("NA x" left " y" top " w" Ants.SIZE " h" Ants.SIZE)
            ; They come in from the left and right edge.
            fromLeft := Random(0, 1)
            Ants.all.Push({ win: win
                , x: fromLeft ? left - 30 : left + width + 30
                , y: top + Random(0, height)
                , angle: (fromLeft ? 0 : 180) + Random(-40, 40)
                , speed: Random(2.0, 5.0)
                , scale: Random(0.7, 1.2) * A_ScreenDPI / 96
                , rest: 0
                , step: Random(0, 6) })
        }
        SetTimer(Ants.tick, 33)
    }

    static Stop() {
        if (!Ants.all.Length) {
            return
        }
        SetTimer(Ants.tick, 0)
        for ant in Ants.all {
            ant.win.Destroy()
        }
        Ants.all := []
        Ants.CloseCanvas()
    }

    static Step() {
        if (A_TickCount > Ants.until) {
            Ants.Stop()
            return
        }
        left := SysGet(76), top := SysGet(77), width := SysGet(78), height := SysGet(79)
        for ant in Ants.all {
            if (ant.rest > 0) {
                ant.rest--
                continue
            }
            if (Random(1, 250) = 1) {
                ant.rest := Random(10, 60)
            }
            outside := ant.x < left || ant.x > left + width || ant.y < top || ant.y > top + height
            if (outside) {
                ; turn towards the middle
                dx := left + width / 2 - ant.x
                dy := top + height / 2 - ant.y
                aim := DllCall("msvcrt\atan2", "Double", dy, "Double", dx, "Cdecl Double") * 57.29578
                turn := Mod(aim - ant.angle + 900, 360) - 180
                ant.angle += Max(-12, Min(12, turn))
            } else {
                ant.angle += Random(-9.0, 9.0)
            }
            ant.angle := Mod(ant.angle + 720, 360)
            ant.x += Cos(ant.angle / 57.29578) * ant.speed
            ant.y += Sin(ant.angle / 57.29578) * ant.speed
            ant.step += ant.speed / 4
            Ants.Draw(ant)
        }
    }

    static OpenCanvas() {
        GdipHelper.Startup()
        info := Buffer(40, 0)
        NumPut("UInt", 40, "Int", Ants.SIZE, "Int", -Ants.SIZE, "UShort", 1, "UShort", 32, info)
        Ants.hdc := DllCall("CreateCompatibleDC", "Ptr", 0, "Ptr")
        Ants.hbm := DllCall("CreateDIBSection", "Ptr", 0, "Ptr", info, "UInt", 0, "Ptr*", 0, "Ptr", 0, "UInt", 0, "Ptr")
        Ants.old := DllCall("SelectObject", "Ptr", Ants.hdc, "Ptr", Ants.hbm, "Ptr")
        g := 0
        DllCall("gdiplus\GdipCreateFromHDC", "Ptr", Ants.hdc, "Ptr*", &g)
        Ants.gfx := g
        GdipHelper.SetSmoothingMode(g, 4)
        Ants.brush := GdipHelper.BrushCreateSolid(0xFF2A1810)
        Ants.pen := GdipHelper.PenCreate(0xFF2A1810, 1.5)
    }

    static CloseCanvas() {
        GdipHelper.DisposePen(Ants.pen)
        GdipHelper.DisposeBrush(Ants.brush)
        GdipHelper.DisposeGraphics(Ants.gfx)
        DllCall("SelectObject", "Ptr", Ants.hdc, "Ptr", Ants.old)
        DllCall("DeleteObject", "Ptr", Ants.hbm)
        DllCall("DeleteDC", "Ptr", Ants.hdc)
    }

    ; Draw one ant, seen from above, and put it where it walks.
    static Draw(ant) {
        g := Ants.gfx
        half := Ants.SIZE / 2
        GdipHelper.Clear(g, 0)
        DllCall("gdiplus\GdipResetWorldTransform", "Ptr", g)
        DllCall("gdiplus\GdipTranslateWorldTransform", "Ptr", g, "Float", half, "Float", half, "Int", 0)
        DllCall("gdiplus\GdipRotateWorldTransform", "Ptr", g, "Float", ant.angle, "Int", 0)
        DllCall("gdiplus\GdipScaleWorldTransform", "Ptr", g, "Float", ant.scale / 1.5, "Float", ant.scale / 1.5, "Int", 0)
        for side in [-1, 1] {
            Loop 3 {
                ; Neighboring legs swing against each other.
                swing := Sin(ant.step + (A_Index + (side + 1) / 2) * 3.14159) * 3
                root := A_Index * 3 - 5
                foot := (A_Index - 2) * 8 + swing
                Ants.Line(root, 0, (root + foot) / 2 + 1, side * 7)
                Ants.Line((root + foot) / 2 + 1, side * 7, foot, side * 12)
            }
            Ants.Line(11, 0, 17, side * 5)
        }
        Ants.Oval(-19, -5, 14, 10)
        Ants.Oval(-6, -3, 11, 6)
        Ants.Oval(4, -4, 9, 8)
        x := Round(ant.x - half)
        y := Round(ant.y - half)
        DllCall("UpdateLayeredWindow", "Ptr", ant.win.Hwnd, "Ptr", 0
            , "Int64*", (x & 0xFFFFFFFF) | (y << 32), "Int64*", Ants.SIZE | (Ants.SIZE << 32)
            , "Ptr", Ants.hdc, "Int64*", 0, "UInt", 0, "UInt*", 0x01FF0000, "UInt", 2)
    }

    static Line(x1, y1, x2, y2) {
        DllCall("gdiplus\GdipDrawLine", "Ptr", Ants.gfx, "Ptr", Ants.pen, "Float", x1, "Float", y1, "Float", x2, "Float", y2)
    }

    static Oval(x, y, w, h) {
        DllCall("gdiplus\GdipFillEllipse", "Ptr", Ants.gfx, "Ptr", Ants.brush, "Float", x, "Float", y, "Float", w, "Float", h)
    }
}
