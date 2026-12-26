#Requires -Version 5.1
# Make a per-user shortcut. Only -LocalServer opts into starting Rex at launch.
[CmdletBinding(SupportsShouldProcess)]
param(
    [string] $AppDirectory = (Join-Path $PSScriptRoot '..\dist\Rex Rune'),
    [string] $ShortcutDirectory = [Environment]::GetFolderPath('Programs'),
    [ValidatePattern('\A[A-Za-z0-9][A-Za-z0-9_-]{0,39}\z')]
    [string] $ProfileName,
    [ValidatePattern('\A[A-Za-z0-9][A-Za-z0-9._-]{0,62}\z')]
    [string] $SshAlias,
    [string] $LocalServer,
    [switch] $StartTailscale,
    [string] $ThemeFile
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (($SshAlias -or $ThemeFile -or $LocalServer) -and !$ProfileName) {
    throw 'Use -ProfileName to keep new settings separate from your current workspace.'
}
if ($LocalServer -and $SshAlias) { throw 'Choose either a local server or an SSH host.' }
if ($StartTailscale -and !$LocalServer) { throw '-StartTailscale requires -LocalServer.' }
if (!$ShortcutDirectory) { throw 'No per-user Start menu found.' }
$exe = Get-Item -LiteralPath (Join-Path $AppDirectory 'Rex Rune.exe')
$folder = Get-Item -LiteralPath $ShortcutDirectory
if ($exe.PSIsContainer -or !$folder.PSIsContainer) { throw 'Check the app and shortcut folders.' }
$name = if ($ProfileName) { "Rex Rune - $ProfileName" } else { 'Rex Rune' }
$link = Join-Path $folder.FullName "$name.lnk"
if (Test-Path -LiteralPath $link) { throw "Shortcut already exists: $link" }

$arguments = ''
$newProfile = $false
if ($ProfileName) {
    $base = if ($env:REX_CONFIG_DIR) { $env:REX_CONFIG_DIR } else { Join-Path $env:APPDATA 'rex-rune' }
    if ($base -notmatch '\A[A-Za-z]:[\\/]') { throw 'Use a local absolute settings folder.' }
    $profileDir = Join-Path $base "profiles\start-$ProfileName"
    $settings = Join-Path $profileDir 'workspace.json'
    $arguments = '--config "' + $settings + '"'
    $newProfile = !(Test-Path -LiteralPath $profileDir)
    if (!$newProfile) {
        if ($SshAlias -or $ThemeFile -or !(Test-Path -LiteralPath $settings -PathType Leaf)) {
            throw 'Profile already exists. To reuse its workspace, omit -SshAlias and -ThemeFile.'
        }
    }
    if ($env:REX_SERVER -and !$LocalServer) {
        Write-Warning 'REX_SERVER takes priority over a saved host when the app starts.'
    }
}
if ($LocalServer) {
    $server = Get-Item -LiteralPath $LocalServer
    $launcher = Get-Item -LiteralPath (Join-Path $exe.DirectoryName 'Rex Local.exe')
    if ($server.PSIsContainer -or $server.FullName -notmatch '\A[A-Za-z]:[\\/].*[\\/]rex\.exe\z' -or
        $launcher.PSIsContainer -or $launcher.FullName -notmatch '\A[A-Za-z]:[\\/]') {
        throw 'Choose a local Rex Rune build and the path to rex.exe.'
    }
}
if ($ThemeFile) {
    $palette = Get-Item -LiteralPath $ThemeFile
    # Match the client limits. Rex Rune parses the palette when it loads the workspace.
    if ($palette -isnot [IO.FileInfo] -or $palette.Name.StartsWith('.') -or
        $palette.Name.Contains('..') -or $palette.Length -gt 256KB) {
        throw 'Choose a custom theme file up to 256 KiB with a plain file name.'
    }
}

if (!$PSCmdlet.ShouldProcess($link, 'Create Rex Rune shortcut and any new profile')) { return }
$shell = New-Object -ComObject WScript.Shell
$pending = Join-Path $folder.FullName ("rex-rune-" + [guid]::NewGuid() + ".lnk")
$shortcut = $shell.CreateShortcut($pending)
if ($LocalServer) {
    $shortcut.TargetPath = $launcher.FullName
    $arguments = '--server "' + $server.FullName + '" --config "' + $settings + '"'
    $shortcut.Description = 'Start the local Rex server and open Rex Rune'
    if ($StartTailscale) {
        $arguments += ' --tailscale'
        $shortcut.Description = 'Start Rex with owner-only Tailscale access and open Rex Rune'
    }
} else {
    $shortcut.TargetPath = $exe.FullName
}
$shortcut.Arguments = $arguments
$shortcut.IconLocation = $exe.FullName + ',0'
$shortcut.WorkingDirectory = $exe.DirectoryName

if ($newProfile) {
    $data = @{}
    if ($SshAlias -or $LocalServer) {
        $endpoint = if ($LocalServer) { 'unix:///rex/server.sock' } else { "ssh://$SshAlias" }
        $data.hosts = @(@{ label = $ProfileName; endpoint = $endpoint; remote_control = $false })
        $data.last_host = $endpoint
        $data.client_label = 'Windows'
        $data.sync_shared_hosts = $false
        $data.local_rex_config = $false
    }
    if ($ThemeFile) {
        $data.chrome_theme = 'custom:' + $palette.BaseName
        $data.terminal_theme = 'follow_chrome'
        $data.terminal_theme_chosen = $true
        $data.match_system_appearance = $false
    }
    New-Item -ItemType Directory -Path $profileDir | Out-Null
    if ($ThemeFile) {
        $themes = New-Item -ItemType Directory -Path (Join-Path $profileDir 'themes')
        [IO.File]::Copy($palette.FullName, (Join-Path $themes.FullName $palette.Name))
    }
    $json = ConvertTo-Json -InputObject $data -Depth 5
    $writer = [IO.StreamWriter]::new([IO.File]::Open($settings, 'CreateNew', 'Write', 'None'))
    try { $writer.WriteLine($json) } finally { $writer.Dispose() }
}
try {
    $shortcut.Save()
    # File.Move also refuses a link created by someone else after the check.
    [IO.File]::Move($pending, $link)
} finally {
    if (Test-Path -LiteralPath $pending) { Remove-Item -LiteralPath $pending }
}
Write-Output "Created $link"
