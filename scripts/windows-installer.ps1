# windows-installer.ps1: the zip's files as an NSIS installer for one user. Run windows-zip.ps1 first.
Set-Location (Join-Path $PSScriptRoot '..') -ErrorAction Stop
. (Join-Path $PSScriptRoot 'receipt.ps1')
$version = ((cargo pkgid) -split '[#@]')[-1]
if ($version -notmatch '^[0-9]') { throw "windows-installer: cargo pkgid names no version" }
$arch = @{ AMD64 = 'x86_64'; ARM64 = 'aarch64' }[$env:PROCESSOR_ARCHITECTURE]
if (-not $arch) { throw "windows-installer: no name for $env:PROCESSOR_ARCHITECTURE" }
# huacnlee's cargo always writes ./target.
$out = (Resolve-Path (Join-Path 'target' 'release') -ErrorAction Stop).Path
$makensis = if ($env:MAKENSIS) { $env:MAKENSIS } else { Join-Path ${env:ProgramFiles(x86)} 'NSIS\makensis.exe' }
if (-not (Test-Path $makensis)) { throw "windows-installer: no makensis at $makensis; install NSIS or set MAKENSIS" }
$setup = Join-Path $out "ELYTerminal-$version-windows-$arch-setup.exe"
$icon = (Resolve-Path 'assets/icons/elyterminal.ico' -ErrorAction Stop).Path
$stage = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
New-Item -ItemType Directory $stage -ErrorAction Stop | Out-Null
try {
    foreach ($file in 'elyterminal.exe', 'conpty.dll', 'OpenConsole.exe', 'OpenConsoleProxy.dll', 'LICENSE-conpty') {
        if (-not (Test-Path (Join-Path $out $file))) { throw "windows-installer: $out lacks $file; run scripts/windows-zip.ps1 first" }
        Copy-Item (Join-Path $out $file) $stage -ErrorAction Stop
    }
    $pinned = Test-Receipt (Join-Path $stage 'elyterminal.exe') (Join-Path $out 'elyterminal.exe.receipt')
    & $makensis /V2 /INPUTCHARSET UTF8 "/DVERSION=$version" "/DSTAGE=$stage" "/DOUTFILE=$setup" "/DICON=$icon" 'packaging\windows\installer.nsi'
    if ($LASTEXITCODE -ne 0) { throw "windows-installer: makensis failed" }
    Write-Output "windows-installer: the installer compresses the build, so it is not reopened; its staged input matched sha256 $pinned"
} finally { Remove-Item -Recurse -Force -LiteralPath $stage }
Write-Output "windows-installer: $setup"
