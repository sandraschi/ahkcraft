#Requires AutoHotkey v2.0+
#SingleInstance Force
#Include ..\lib\ScriptletErrorHandler.ahk

OnError(LogError)

class SystemInfo {
    static name := "System Information"
    static description := "Displays detailed system information"
    static category := "System"
    static hotkey := "^!s"
    
    static Run() {
        try {
            ; Get system information
            monitorCount := MonitorGetCount()
            primaryMonitor := MonitorGetPrimary()
            freeSpace := DriveGetSpaceFree("C:")
            addresses := SysGetIPAddresses()
            
            ; Format information
            info := "=== System Information ===`n"
            info .= "Computer Name: " . A_ComputerName . "`n"
            info .= "OS Version: " . A_OSVersion . " (" . (A_Is64bitOS ? "64" : "32") . "-bit)`n"
            info .= "Username: " . A_UserName . "`n"
            info .= "IP Address: " . (addresses.Length ? addresses[1] : "none") . "`n"
            info .= "Monitor Count: " . monitorCount . " (Primary: " . primaryMonitor . ")`n"
            info .= "Screen Resolution: " . A_ScreenWidth . "x" . A_ScreenHeight . "@" . A_ScreenDPI . " DPI`n"
            info .= "Free Disk Space (C:): " . Round(freeSpace / 1024, 1) . " GB"
            
            ; Display in a GUI
            infoGui := Gui("+AlwaysOnTop", "System Information")
            infoGui.SetFont("s10", "Consolas")
            infoGui.Add("Text", "w600", info)
            infoGui.Add("Button", "Default w80", "OK").OnEvent("Click", (*) => infoGui.Destroy())
            
        ; Add exit handlers
        infoGui.OnEvent("Close", (*) => ExitApp())
        infoGui.OnEvent("Escape", (*) => ExitApp())
        infoGui.Show()
        } catch as e {
            OutputDebug("SystemInfo error: " . e.Message)
        }
    }
    
    static Init() {
        SystemInfo.Run()
    }
}

SystemInfo.Init()
