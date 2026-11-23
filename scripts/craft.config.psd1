# craft.config.psd1 - per-repo settings for start.ps1 and scripts\release.ps1.
# Generated for RegexCraft; per-repo settings live here. Standard:
# standards\rust-artcraft\CRAFT_START_AND_RELEASE.md
# Smoke arguments: {db} becomes a throwaway database path. Empty list = no such smoke.
@{
    Name        = 'regexcraft'
    Display     = 'RegexCraft'
    AppPackage  = 'regexcraft-app'
    AppBin      = 'regexcraft-app'
    AppSmoke    = @('--smoke')
    CliPackage  = 'regexcraft-mcp'
    CliBin      = 'regexcraft-mcp'
    CliSmoke    = @('--db', '{db}', 'status')
    McpArgs     = @('--mcp')
    McpSmoke    = @('--mcp')
    Installer   = $true
    Mcpb        = $true
    Floor       = $true
}
