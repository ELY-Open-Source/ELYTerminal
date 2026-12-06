# windows-zip.ps1: the release build with icon and ConPTY, zipped.
Set-Location (Join-Path $PSScriptRoot '..') -ErrorAction Stop
$cargo = cargo --version
if ($LASTEXITCODE -ne 0) { throw "windows-zip: cargo --version failed" }
Write-Output "windows-zip: $cargo"
if ($cargo -notmatch 'huacnlee') { throw "windows-zip: cargo is not huacnlee's: https://huacnlee.github.io/cargo/" }
$start = Get-Date
cargo clean --release -p elyterminal
if ($LASTEXITCODE -ne 0) { throw "windows-zip: cargo clean failed" }
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw "windows-zip: cargo build failed" }
$version = ((cargo pkgid) -split '[#@]')[-1]
if ($version -notmatch '^[0-9]') { throw "windows-zip: cargo pkgid names no version" }
$arch = @{ AMD64 = 'x86_64'; ARM64 = 'aarch64' }[$env:PROCESSOR_ARCHITECTURE]
if (-not $arch) { throw "windows-zip: no name for $env:PROCESSOR_ARCHITECTURE" }
# huacnlee's cargo always writes ./target.
$out = Join-Path 'target' 'release'
$exe = Join-Path $out 'elyterminal.exe'
if ((Get-Item $exe -ErrorAction Stop).LastWriteTime -lt $start) { throw "windows-zip: $exe is older than this build" }
$built = (Get-FileHash $exe -Algorithm SHA256 -ErrorAction Stop).Hash
Write-Output "windows-zip: built binary sha256 $built"
$zip = Join-Path $out "ELYTerminal-$version-windows-$arch.zip"
Copy-Item 'vendor/conpty/LICENSE' (Join-Path $out 'LICENSE-conpty') -ErrorAction Stop
$files = 'elyterminal.exe', 'conpty.dll', 'OpenConsole.exe', 'OpenConsoleProxy.dll', 'LICENSE-conpty' | ForEach-Object { Join-Path $out $_ }
Compress-Archive -Force -Path $files -DestinationPath $zip -ErrorAction Stop
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::OpenRead((Resolve-Path $zip -ErrorAction Stop).Path)
try {
    $stream = $archive.GetEntry('elyterminal.exe').Open()
    try { $packed = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash } finally { $stream.Dispose() }
} finally { $archive.Dispose() }
Write-Output "windows-zip: zipped binary sha256 $packed"
if ($packed -ne $built) { throw "windows-zip: $zip holds another elyterminal.exe" }
Write-Output "windows-zip: $zip"
