# craft.config.psd1 - AhkCraft. The window takes no port.
# The bridge on 10764 is a copy of the same program, ahkcraft-bridge-*.exe.
@{
    Name        = 'ahkcraft'
    Display     = 'AhkCraft'
    AppPackage  = 'ahkcraft-app'
    AppBin      = 'ahkcraft-app'
    AppSmoke    = @('--smoke')
    CliPackage  = 'ahkcraft-mcp'
    CliBin      = 'ahkcraft-mcp'
    CliSmoke    = @('status')
    McpArgs     = @('--automation-read-root', '.', '--automation-write-root', '.', '--mcp')
    McpSmoke    = @('--automation-read-root', '.', '--automation-write-root', '.', '--mcp')
    Installer   = $true
    Mcpb        = $false
    Floor       = $true
}
