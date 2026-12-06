# windows-zip.ps1: the release build with icon and ConPTY, zipped.
Set-Location (Join-Path $PSScriptRoot '..') -ErrorAction Stop
. (Join-Path $PSScriptRoot 'receipt.ps1')
$cargo = cargo --version
if ($LASTEXITCODE -ne 0) { throw "windows-zip: cargo --version failed" }
Write-Output "windows-zip: $cargo"
if ($cargo -notmatch 'huacnlee') { throw "windows-zip: cargo is not huacnlee's: https://huacnlee.github.io/cargo/" }
$commit = Get-ReceiptSource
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
$pinned = Get-ReceiptHash $exe
Write-Receipt $exe $commit $pinned
Copy-Item 'vendor/conpty/LICENSE' (Join-Path $out 'LICENSE-conpty') -ErrorAction Stop
$stage = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
New-Item -ItemType Directory $stage -ErrorAction Stop | Out-Null
try {
    foreach ($file in 'elyterminal.exe', 'conpty.dll', 'OpenConsole.exe', 'OpenConsoleProxy.dll', 'LICENSE-conpty') {
        Copy-Item (Join-Path $out $file) $stage -ErrorAction Stop
    }
    Test-ReceiptMatch (Join-Path $stage 'elyterminal.exe') $pinned 'windows-zip: staged'
    $zip = Join-Path $out "ELYTerminal-$version-windows-$arch.zip"
    Compress-Archive -Force -Path (Join-Path $stage '*') -DestinationPath $zip -ErrorAction Stop
    $reopened = Join-Path $stage 'reopened'
    Expand-Archive -LiteralPath $zip -DestinationPath $reopened -ErrorAction Stop
    Test-ReceiptMatch (Join-Path $reopened 'elyterminal.exe') $pinned "windows-zip: the finished zip's"
} finally { Remove-Item -Recurse -Force -LiteralPath $stage }
Write-Output "windows-zip: $zip"
