# Release build receipts, as scripts/receipt.sh: a run pins its build's sha256 once; BINARY.receipt serves a later process.

function Get-ReceiptHash([string]$File) {
    (Get-FileHash -LiteralPath $File -Algorithm SHA256 -ErrorAction Stop).Hash.ToLowerInvariant()
}

# The commit a release build takes; release builds take a committed tree, so changes are refused.
function Get-ReceiptSource {
    $commit = git rev-parse --verify HEAD
    if ($LASTEXITCODE -ne 0) { throw "receipt: git names no commit" }
    $changes = git status --porcelain
    if ($LASTEXITCODE -ne 0) { throw "receipt: git status failed" }
    if ($changes) { throw "receipt: the tree has changes not in $commit; release builds take a committed tree" }
    $commit
}

# $File must hold the pinned build.
function Test-ReceiptMatch([string]$File, [string]$Sha256, [string]$What) {
    $have = Get-ReceiptHash $File
    if ($have -ne $Sha256) { throw "receipt: $What $File has sha256 $have, not the build's $Sha256" }
    Write-Host "receipt: $What $File sha256 $have is the build's"
}

# The build's result, kept for a consumer started later.
function Write-Receipt([string]$Binary, [string]$Commit, [string]$Sha256) {
    $built = [DateTime]::UtcNow.ToString("yyyy-MM-dd'T'HH:mm:ss'Z'", [Globalization.CultureInfo]::InvariantCulture)
    Set-Content -LiteralPath "$Binary.receipt" -Encoding ascii -ErrorAction Stop -Value "commit $Commit", "built $built", "sha256 $Sha256"
    Write-Host "receipt: $Binary built $built from $Commit, sha256 $Sha256"
}

# A later process's private copy against all the receipt says; returns the pinned sha256.
function Test-Receipt([string]$Copy, [string]$Receipt) {
    if (-not (Test-Path -LiteralPath $Receipt -PathType Leaf)) { throw "receipt: no receipt at $Receipt; build again" }
    $fields = @{}
    foreach ($line in Get-Content -LiteralPath $Receipt -ErrorAction Stop) {
        $key, $value = $line -split ' ', 2
        $fields[$key] = $value
    }
    $source = Get-ReceiptSource
    if ($fields['commit'] -ne $source) { throw "receipt: $Receipt is the build of '$($fields['commit'])', not of $source; build again" }
    $built = [DateTime]::MinValue
    $styles = [Globalization.DateTimeStyles]::AssumeUniversal -bor [Globalization.DateTimeStyles]::AdjustToUniversal
    if (-not [DateTime]::TryParseExact($fields['built'], "yyyy-MM-dd'T'HH:mm:ss'Z'", [Globalization.CultureInfo]::InvariantCulture, $styles, [ref]$built)) {
        throw "receipt: build time '$($fields['built'])' does not parse"
    }
    if ($built -gt [DateTime]::UtcNow) { throw "receipt: build time $($fields['built']) lies after now" }
    if ($fields['sha256'] -notmatch '^[0-9a-f]{64}$') { throw "receipt: $Receipt names no sha256" }
    Write-Host "receipt: $Receipt names the build of $source, built $($fields['built'])"
    Test-ReceiptMatch $Copy $fields['sha256'] 'copy of'
    $fields['sha256']
}
