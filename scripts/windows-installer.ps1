# windows-installer.ps1: the zip's files as an NSIS installer for one user. Run windows-zip.ps1 first.
Set-Location (Join-Path $PSScriptRoot '..') -ErrorAction Stop
$version = ((cargo pkgid) -split '[#@]')[-1]
if ($version -notmatch '^[0-9]') { throw "windows-installer: cargo pkgid names no version" }
$arch = @{ AMD64 = 'x86_64'; ARM64 = 'aarch64' }[$env:PROCESSOR_ARCHITECTURE]
if (-not $arch) { throw "windows-installer: no name for $env:PROCESSOR_ARCHITECTURE" }
# huacnlee's cargo always writes ./target.
$out = (Resolve-Path (Join-Path 'target' 'release') -ErrorAction Stop).Path
foreach ($file in 'elyterminal.exe', 'conpty.dll', 'OpenConsole.exe', 'OpenConsoleProxy.dll', 'LICENSE-conpty') {
    if (-not (Test-Path (Join-Path $out $file))) { throw "windows-installer: $out lacks $file; run scripts/windows-zip.ps1 first" }
}
$zip = Join-Path $out "ELYTerminal-$version-windows-$arch.zip"
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::OpenRead((Resolve-Path $zip -ErrorAction Stop).Path)
try {
    $stream = $archive.GetEntry('elyterminal.exe').Open()
    try { $zipped = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash } finally { $stream.Dispose() }
} finally { $archive.Dispose() }
$built = (Get-FileHash (Join-Path $out 'elyterminal.exe') -Algorithm SHA256 -ErrorAction Stop).Hash
Write-Output "windows-installer: binary sha256 $built"
if ($built -ne $zipped) { throw "windows-installer: $out\elyterminal.exe is not the one in $zip; run scripts/windows-zip.ps1 again" }
$makensis = if ($env:MAKENSIS) { $env:MAKENSIS } else { Join-Path ${env:ProgramFiles(x86)} 'NSIS\makensis.exe' }
if (-not (Test-Path $makensis)) { throw "windows-installer: no makensis at $makensis; install NSIS or set MAKENSIS" }
$setup = Join-Path $out "ELYTerminal-$version-windows-$arch-setup.exe"
$icon = (Resolve-Path 'assets/icons/elyterminal.ico' -ErrorAction Stop).Path
& $makensis /V2 /INPUTCHARSET UTF8 "/DVERSION=$version" "/DSTAGE=$out" "/DOUTFILE=$setup" "/DICON=$icon" 'packaging\windows\installer.nsi'
if ($LASTEXITCODE -ne 0) { throw "windows-installer: makensis failed" }
Write-Output "windows-installer: $setup"
