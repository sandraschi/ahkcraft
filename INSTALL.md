# Installing AhkCraft

You need Windows 10 or 11. To run scripts you also need [AutoHotkey v2](https://www.autohotkey.com/); take the newest 2.0 version. Browsing, checking and editing scripts work without it.

## Which file

All files are on the [releases page](https://github.com/sandraschi/ahkcraft/releases).

| File | For |
|---|---|
| `ahkcraft-<version>-setup.exe` | Most people. Installs the window and the command line for your account, without administrator rights, in `%LOCALAPPDATA%\Programs\AhkCraft`, with an entry in the Start menu |
| `ahkcraft-app.exe` | The window alone, without installing |
| `ahkcraft-mcp.exe` | Command line and agent server alone |
| `ahkcraft-v<version>.mcpb` | Claude Desktop: open the file there and keep the suggested folder, or choose another one that contains a folder `scriptlets` with your scripts |
| `ahkcraft-<version>-windows-x64-portable.zip` | Used by the Craft launcher; the same programs again |
| `SHA256SUMS.txt` | Checksums of all files |

## If Windows warns

The programs are not signed, so Windows does not know them and may show "Windows protected your PC". Choose **More info**, then **Run anyway**. To check first that the file is the published one, compare the checksum with `SHA256SUMS.txt`:

```powershell
Get-FileHash .\ahkcraft-0.2.0-setup.exe
```

Antivirus programs may distrust any program that starts scripts. If yours does, please report it as an issue.

## First start

Your scripts are unpacked to `%USERPROFILE%\AhkCraft\library`. The welcome screen shows whether the library, AutoHotkey and the bridge were found.

## Updating

Close the window and any AI program that uses AhkCraft, then run the new installer. Your own changes to scripts stay, and running scripts keep running. The bridge, the small server that starts the scripts, runs from its own copy, so it does not block the update. It is replaced the next time you start or stop a script. To do it at once:

```powershell
ahkcraft-mcp bridge stop
ahkcraft-mcp bridge start
```

The installer does not add the command line to PATH. Without PATH the program is `%LOCALAPPDATA%\Programs\AhkCraft\ahkcraft-mcp.exe`.

## Removing

Close any AI program that uses AhkCraft. End the bridge with `ahkcraft-mcp bridge stop` (see above for the path), then use **Uninstall AhkCraft** in the Start menu. Your scripts in `%USERPROFILE%\AhkCraft` stay. Delete that folder yourself if you want them gone.

## From source

See [README.md](README.md), Build from source, and [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).
