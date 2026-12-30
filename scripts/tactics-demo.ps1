param(
    [string]$Executable = (Join-Path $PSScriptRoot '../dist/Noctacord.exe')
)

$ErrorActionPreference = 'Stop'
$app = (Resolve-Path -LiteralPath $Executable).Path
$fixture = Join-Path $PSScriptRoot '../tests/fixtures/home'
$demo = Join-Path ([IO.Path]::GetTempPath()) ('rustcord-tactics-demo-' + [guid]::NewGuid())
$start = [Diagnostics.ProcessStartInfo]::new($app)
$start.UseShellExecute = $false
$start.Environment['RUSTCORD_OFFLINE'] = '1'
$start.Environment['RUSTCORD_HOME'] = $demo
$start.Environment['RUSTCORD_OPEN'] = 'members,channel:1565443437363200010'

Copy-Item -LiteralPath $fixture -Destination $demo -Recurse
try {
    $config = New-Item -ItemType Directory -Force -Path (Join-Path $demo 'config')
    'minimize_to_tray = false' | Set-Content -LiteralPath (Join-Path $config.FullName 'settings.toml')
    $process = [Diagnostics.Process]::Start($start)
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) {
        throw "Noctacord exited with code $($process.ExitCode)."
    }
} finally {
    $temp = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
    $resolved = (Resolve-Path -LiteralPath $demo).Path
    if ([IO.Path]::GetDirectoryName($resolved).TrimEnd('\') -eq $temp.TrimEnd('\') -and
        [IO.Path]::GetFileName($resolved) -match '^rustcord-tactics-demo-[0-9a-f-]{36}$') {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
