#Requires AutoHotkey v2.0+
#SingleInstance Force
Persistent()
#Include %A_ScriptDir%\lib\ScriptletErrorHandler.ahk

; ==============================================================================
; System Shortcuts
; @name: System Shortcuts
; @version: 1.1.0
; @description: Keys for shutdown, restart, sign out, hibernate and sleep, for showing hidden files and file extensions, and for a few Windows tools. Shutdown, restart and sign out ask first.
; @category: system
; @author: Sandra
; @hotkeys: ^!+s, ^!+r, ^!+l, ^!+h, ^!+x, ^!h, ^!+f, ^!+b, ^!+p, ^!+del, ^!+g, ^!+c, ^+h
; @enabled: true
; @priority: 20
; @tag: system, shortcuts, power-management, admin, utilities, productivity, hotkeys
; @dependencies:
; ==============================================================================

; Error handling - log to file instead of showing popups
OnError(LogError)

; =============================================================================
; CONFIGURATION
; =============================================================================
; Power Management
POWER_SHUTDOWN := "^!+s"      ; Ctrl+Alt+Shift+S - Shutdown
POWER_RESTART := "^!+r"       ; Ctrl+Alt+Shift+R - Restart
POWER_LOGOFF := "^!+l"        ; Ctrl+Alt+Shift+L - Sign out
POWER_HIBERNATE := "^!+h"     ; Ctrl+Alt+Shift+H - Hibernate
POWER_SLEEP := "^!+x"         ; Ctrl+Alt+Shift+X - Sleep

; System Toggles
TOGGLE_HIDDEN_FILES := "^!h"  ; Ctrl+Alt+H - Toggle hidden files
TOGGLE_FILE_EXT := "^!+f"     ; Ctrl+Alt+Shift+F - Toggle file extensions

; System Actions
EMPTY_RECYCLE_BIN := "^!+b"       ; Ctrl+Alt+Shift+B - Empty Recycle Bin
OPEN_SYSTEM_PROPERTIES := "^!+p"  ; Ctrl+Alt+Shift+P - System Properties
OPEN_TASK_MANAGER := "^!+del"     ; Ctrl+Alt+Shift+Del - Task Manager
OPEN_DEVICE_MANAGER := "^!+g"     ; Ctrl+Alt+Shift+G - Device Manager
OPEN_DISK_CLEANUP := "^!+c"       ; Ctrl+Alt+Shift+C - Disk Cleanup

; Help Screen
SHOW_HELP := "^+h"                ; Ctrl+Shift+H - Show help screen

; =============================================================================
; MAIN SCRIPT
; =============================================================================
SetWorkingDir(A_ScriptDir)

; Shutdown codes: 9 = shut down and power off, 2 = restart, 0 = sign out
Hotkey(POWER_SHUTDOWN, (*) => ConfirmPower("Shut down this PC?", 9))
Hotkey(POWER_RESTART, (*) => ConfirmPower("Restart this PC?", 2))
Hotkey(POWER_LOGOFF, (*) => ConfirmPower("Sign out?", 0))
Hotkey(POWER_HIBERNATE, (*) => DllCall("PowrProf\SetSuspendState", "Int", 1, "Int", 0, "Int", 0))
Hotkey(POWER_SLEEP, (*) => DllCall("PowrProf\SetSuspendState", "Int", 0, "Int", 0, "Int", 0))

Hotkey(TOGGLE_HIDDEN_FILES, ToggleHiddenFiles)
Hotkey(TOGGLE_FILE_EXT, ToggleFileExtensions)

Hotkey(EMPTY_RECYCLE_BIN, EmptyRecycleBin)
Hotkey(OPEN_SYSTEM_PROPERTIES, (*) => OpenTool("control.exe sysdm.cpl", "System Properties"))
Hotkey(OPEN_TASK_MANAGER, (*) => OpenTool("taskmgr.exe", "Task Manager"))
Hotkey(OPEN_DEVICE_MANAGER, (*) => OpenTool("devmgmt.msc", "Device Manager"))
Hotkey(OPEN_DISK_CLEANUP, (*) => OpenTool("cleanmgr.exe", "Disk Cleanup"))
Hotkey(SHOW_HELP, (*) => ShowHelp())

TrayTip("Ctrl+Shift+H shows all keys", "System Shortcuts")
SetTimer(() => TrayTip(), -3000)

; =============================================================================
; FUNCTIONS
; =============================================================================
; "No" is the default button, so Enter alone never ends the session.
ConfirmPower(question, code) {
    if (MsgBox(question "`nUnsaved work in open programs can be lost.", "System Shortcuts", "YesNo Icon! Default2 262144") = "Yes") {
        Shutdown(code)
    }
}

ShowHelp() {
    MsgBox(HelpText(), "System Shortcuts Help")
}

HelpText() {
    return "Power (the first three ask first)`n"
        . HelpLine(POWER_SHUTDOWN, "Shut down")
        . HelpLine(POWER_RESTART, "Restart")
        . HelpLine(POWER_LOGOFF, "Sign out")
        . HelpLine(POWER_HIBERNATE, "Hibernate")
        . HelpLine(POWER_SLEEP, "Sleep")
        . "`nExplorer`n"
        . HelpLine(TOGGLE_HIDDEN_FILES, "Show or hide hidden files")
        . HelpLine(TOGGLE_FILE_EXT, "Show or hide file extensions")
        . "`nTools`n"
        . HelpLine(EMPTY_RECYCLE_BIN, "Empty the Recycle Bin (asks first)")
        . HelpLine(OPEN_SYSTEM_PROPERTIES, "System Properties")
        . HelpLine(OPEN_TASK_MANAGER, "Task Manager")
        . HelpLine(OPEN_DEVICE_MANAGER, "Device Manager")
        . HelpLine(OPEN_DISK_CLEANUP, "Disk Cleanup")
        . HelpLine(SHOW_HELP, "This help")
}

HelpLine(keys, what) {
    return GetHotkeyString(keys) " - " what "`n"
}

; "^!+del" -> "Ctrl+Alt+Shift+Del"
GetHotkeyString(keys) {
    static names := Map("^", "Ctrl+", "!", "Alt+", "+", "Shift+", "#", "Win+")
    str := ""
    while (names.Has(SubStr(keys, 1, 1))) {
        str .= names[SubStr(keys, 1, 1)]
        keys := SubStr(keys, 2)
    }
    return str StrTitle(keys)
}

ToggleHiddenFiles(*) {
    ToggleExplorerSetting("Hidden", 1, 2, "Showing hidden files", "Hiding hidden files")
}

ToggleFileExtensions(*) {
    ToggleExplorerSetting("HideFileExt", 0, 1, "Showing file extensions", "Hiding file extensions")
}

; Switch a value of Explorer's settings between "show" and "hide".
ToggleExplorerSetting(name, show, hide, showing, hiding) {
    static key := "HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced"
    try {
        hidden := RegRead(key, name, hide) = hide
        RegWrite(hidden ? show : hide, "REG_DWORD", key, name)
        RefreshExplorer()
        ShowToolTip(hidden ? showing : hiding)
    } catch as e {
        ShowError("Could not change the Explorer setting", e)
    }
}

EmptyRecycleBin(*) {
    if (MsgBox("Are you sure you want to empty the Recycle Bin?", "Empty Recycle Bin", "YesNo Icon! Default2") = "Yes") {
        try {
            FileRecycleEmpty()
            ShowToolTip("Recycle Bin has been emptied")
        } catch as e {
            ShowError("Failed to empty Recycle Bin", e)
        }
    }
}

OpenTool(command, name) {
    try {
        Run(command)
    } catch as e {
        ShowError("Failed to open " name, e)
    }
}

; =============================================================================
; HELPER FUNCTIONS
; =============================================================================
; Make the desktop and the open Explorer windows read the settings again.
RefreshExplorer() {
    DllCall("shell32\SHChangeNotify", "Int", 0x08000000, "UInt", 0, "Ptr", 0, "Ptr", 0)
    for window in ComObject("Shell.Application").Windows {
        try window.Refresh()
    }
}

ShowToolTip(message, duration := 2000) {
    ToolTip(message)
    SetTimer(() => ToolTip(), -duration)
}

ShowError(message, error) {
    errorMsg := message "`n`nError: " error.Message
    if (error.Extra) {
        errorMsg .= "`n" error.Extra
    }
    MsgBox(errorMsg, "Error", "Iconx")
}
