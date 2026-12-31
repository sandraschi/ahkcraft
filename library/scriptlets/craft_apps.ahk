#Requires AutoHotkey v2.0
#SingleInstance Force
#Warn All, OutputDebug  ; never as a popup
Persistent()
#Include %A_ScriptDir%\lib\ScriptletErrorHandler.ahk
OnError(LogError)

; ==============================================================================
; Craft Apps
; @name: Craft Apps
; @version: 1.0.0
; @description: A table of the craft apps installed on this PC: version, publisher, install date, folder, and whether each one is running.
; @description: Start an app, open its folder or copy the table. Reads the program folders and the list of installed programs; changes nothing.
; @category: utilities
; @author: Sandra
; @hotkeys: ^!+v
; @enabled: true
; @priority: 30
; @tag: craft, apps, versions, inventory
; @dependencies:
; ==============================================================================

KEY_SHOW := "^!+v"    ; Ctrl+Alt+Shift+V - show the table

Hotkey(KEY_SHOW, (*) => CraftApps.Show())
A_TrayMenu.Insert("1&", "Craft Apps`tCtrl+Alt+Shift+V", (*) => CraftApps.Show())
A_TrayMenu.Default := "1&"
CraftApps.Show()

class CraftApps {
    static Win := 0
    static Table := 0
    static Note := 0
    static Rows := []
    static Titles := ["App", "Version", "Running", "Publisher", "Installed", "Folder"]

    static Show() {
        if (!CraftApps.Win) {
            CraftApps.Build()
        }
        CraftApps.Fill()
        CraftApps.Win.Show()
    }

    static Build() {
        win := Gui("+Resize +MinSize640x300", "Craft Apps")
        win.SetFont("s10", "Segoe UI")
        CraftApps.Table := win.AddListView("w980 h560 -Multi", CraftApps.Titles)
        CraftApps.Table.OnEvent("DoubleClick", (table, row) => CraftApps.Start(row))
        CraftApps.Note := win.AddText("w980 h22", "")
        win.AddButton("w110 Default", "&Start").OnEvent("Click", (*) => CraftApps.Start())
        win.AddButton("x+8 w110", "Open &folder").OnEvent("Click", (*) => CraftApps.OpenFolder())
        win.AddButton("x+8 w110", "&Copy table").OnEvent("Click", (*) => CraftApps.Copy())
        win.AddButton("x+8 w110", "&Refresh").OnEvent("Click", (*) => CraftApps.Fill())
        win.OnEvent("Escape", (*) => win.Hide())
        win.OnEvent("Size", (g, state, w, h) => CraftApps.Resize(state, w, h))
        CraftApps.Win := win
    }

    static Resize(state, w, h) {
        if (state = -1) {
            return
        }
        CraftApps.Table.Move(, , w - 24, h - 96)
        CraftApps.Note.Move(, h - 74, w - 24)
        for control in CraftApps.Win {
            if (control.Type = "Button") {
                control.Move(, h - 44)
            }
        }
    }

    static Fill() {
        table := CraftApps.Table
        CraftApps.Rows := CraftApps.Find()
        table.Opt("-Redraw")
        table.Delete()
        icons := IL_Create(CraftApps.Rows.Length, 5)
        old := table.SetImageList(icons)
        if (old) {
            IL_Destroy(old)
        }
        seen := Map(), twice := "", running := 0
        for app in CraftApps.Rows {
            icon := app.exe = "" ? 0 : IL_Add(icons, app.exe)
            table.Add("Icon" (icon ? icon : 9999), CraftApps.Fields(app)*)
            running += app.running = "yes"
            if (seen.Has(app.name) && !InStr(twice, app.name)) {
                twice .= (twice = "" ? "" : ", ") app.name
            }
            seen[app.name] := true
        }
        loop CraftApps.Titles.Length {
            table.ModifyCol(A_Index, "AutoHdr")
        }
        table.Opt("+Redraw")
        CraftApps.Note.Text := CraftApps.Rows.Length " craft apps, " running " running."
            . (twice = "" ? "" : " Installed twice: " twice ".")
    }

    static Fields(app) => [app.name, app.version, app.running, app.publisher, app.date, app.folder]

    ; ---- what the buttons do ----

    static Picked(row := 0) {
        row := row ? row : CraftApps.Table.GetNext()
        if (!row) {
            CraftApps.Note.Text := "Pick an app in the table first."
            return 0
        }
        return CraftApps.Rows[row]
    }

    static Start(row := 0) {
        app := CraftApps.Picked(row)
        if (!app) {
            return
        }
        if (!app.window) {
            CraftApps.Note.Text := app.name " has no window to start here."
            return
        }
        try {
            Run('"' app.exe '"', app.folder)
            CraftApps.Note.Text := app.name " is starting."
        } catch as e {
            CraftApps.Note.Text := app.name " did not start: " e.Message
        }
    }

    static OpenFolder() {
        app := CraftApps.Picked()
        if (app && app.folder != "") {
            Run('explorer.exe "' app.folder '"')
        } else if (app) {
            CraftApps.Note.Text := "The folder of " app.name " is not known."
        }
    }

    ; Tabs between the columns, so it pastes into a spreadsheet.
    static Copy() {
        A_Clipboard := CraftApps.Text()
        CraftApps.Note.Text := "The table is in the clipboard. It pastes into a spreadsheet."
    }

    static Text() {
        text := CraftApps.Line(CraftApps.Titles)
        for app in CraftApps.Rows {
            text .= CraftApps.Line(CraftApps.Fields(app))
        }
        return text
    }

    static Line(fields) {
        line := ""
        for field in fields {
            line .= (A_Index = 1 ? "" : "`t") field
        }
        return line "`r`n"
    }

    ; ---- finding the apps ----

    ; The program folders say what is there, the list of installed programs adds the details.
    ; Neither is complete: some apps are only copied into a folder.
    static Find() {
        installed := CraftApps.Installed()
        programs := EnvGet("ProgramW6432")
        folders := []
        for root in [programs != "" ? programs : A_ProgramFiles, EnvGet("LOCALAPPDATA") "\Programs"] {
            loop files root "\*Craft*", "D" {
                folders.Push(A_LoopFileFullPath)
                loop files A_LoopFileFullPath "\*Craft*", "D" {  ; AniCraft sits inside ArtCraft
                    folders.Push(A_LoopFileFullPath)
                }
            }
        }
        for entry in installed {
            if (entry.folder != "" && DirExist(entry.folder)) {
                folders.Push(entry.folder)
            }
        }

        busy := CraftApps.Busy()
        apps := [], done := Map(), names := Map()
        done.CaseSense := "Off", names.CaseSense := "Off"
        for folder in folders {
            app := done.Has(folder) ? 0 : CraftApps.Look(folder, installed, busy)
            done[folder] := true
            if (app) {
                apps.Push(app)
                names[app.name] := true
            }
        }
        for entry in installed {
            if (!names.Has(entry.name)) {
                names[entry.name] := true
                apps.Push({name: entry.name, version: entry.version, running: "", publisher: entry.publisher
                    , date: entry.date, folder: "", exe: "", window: false})
            }
        }
        return CraftApps.Sorted(apps)
    }

    ; The app in this folder, or 0 if there is none.
    static Look(folder, installed, busy) {
        SplitPath(folder, &name)
        if (!CraftApps.IsCraft(name)) {
            return 0
        }
        stem := folder "\" StrReplace(name, " ", "-")
        exe := "", window := true
        for ending in [".exe", "-app.exe", "-mcp.exe"] {
            if (FileExist(stem ending)) {
                exe := stem ending
                window := ending != "-mcp.exe"
                break
            }
        }
        if (exe = "") {
            return 0
        }
        version := CraftApps.VersionOf(exe)
        found := 0
        for entry in installed {
            same := entry.name = name && (version = "" || version = entry.version)
            if (entry.folder = folder || (!found && entry.folder = "" && same)) {
                found := entry
            }
        }
        if (version = "") {
            version := found ? found.version : "not given"
        }
        running := ""
        for path in busy {
            if (path = exe && window) {
                running := "yes"
                break
            }
            if (InStr(path, folder "\") = 1) {
                running := "helper only"
            }
        }
        date := found && found.date != "" ? found.date : FormatTime(FileGetTime(exe, "C"), "yyyy-MM-dd")
        return {name: name, version: version, running: running, publisher: found ? found.publisher : ""
            , date: date, folder: folder, exe: exe, window: window}
    }

    ; Craft apps in the list of installed programs.
    static Installed() {
        found := []
        SetRegView(64)
        for root in ["HKLM\Software", "HKLM\Software\WOW6432Node", "HKCU\Software"] {
            loop reg root "\Microsoft\Windows\CurrentVersion\Uninstall", "K" {
                key := A_LoopRegKey "\" A_LoopRegName
                ; Some installers add the version or a remark to the name.
                name := RegExReplace(RegRead(key, "DisplayName", ""), "\s+(\d+(\.\d+)+|\(.*\))$")
                if (!CraftApps.IsCraft(name)) {
                    continue
                }
                folder := RTrim(Trim(RegRead(key, "InstallLocation", ""), '" '), "\")
                icon := RegExReplace(Trim(RegRead(key, "DisplayIcon", "")), '^"?([^"]+\.exe)"?.*$', "$1")
                if (folder = "" && InStr(icon, "\")) {
                    SplitPath(icon, , &folder)
                }
                date := RegRead(key, "InstallDate", "")
                found.Push({name: name, version: RegRead(key, "DisplayVersion", ""), folder: folder
                    , publisher: RegRead(key, "Publisher", "")
                    , date: RegExMatch(date, "^\d{8}$") ? RegExReplace(date, "(....)(..)(..)", "$1-$2-$3") : ""})
            }
        }
        return found
    }

    ; "Craft" with a capital C leaves out Minecraft and Warcraft.
    static IsCraft(name) => RegExMatch(name, "Craft") && !RegExMatch(name, "i)^StarCraft")

    static VersionOf(exe) {
        try {
            return RegExReplace(FileGetVersion(exe), "^(\d+\.\d+\.\d+)\.0$", "$1")
        }
        return ""
    }

    ; Full paths of the running programs, as far as Windows tells them.
    static Busy() {
        paths := []
        try {
            for process in ComObjGet("winmgmts:").ExecQuery("SELECT ExecutablePath FROM Win32_Process WHERE ExecutablePath LIKE '%craft%'") {
                paths.Push(process.ExecutablePath)
            }
        }
        return paths
    }

    static Sorted(apps) {
        order := ""
        for app in apps {
            order .= app.name "`t" app.folder "`t" A_Index "`n"
        }
        sorted := []
        loop parse Sort(RTrim(order, "`n")), "`n" {
            sorted.Push(apps[Integer(StrSplit(A_LoopField, "`t")[3])])
        }
        return sorted
    }
}
