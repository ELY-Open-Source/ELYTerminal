# Build receipts, as scripts/receipt.sh: a binary's commit, build time and sha256, kept beside it as BINARY.receipt.

# The commit of the working tree, marked dirty when it differs from that commit.
function Get-ReceiptCommit {
    $commit = git rev-parse HEAD
    if ($LASTEXITCODE -ne 0) { throw "receipt: git names no commit" }
    $changes = git status --porcelain
    if ($LASTEXITCODE -ne 0) { throw "receipt: git status failed" }
    if ($changes) { "$commit-dirty" } else { $commit }
}

# Run by the build right after it wrote the binary.
function Write-Receipt([string]$Binary, [string]$Commit) {
    $sum = (Get-FileHash $Binary -Algorithm SHA256 -ErrorAction Stop).Hash.ToLowerInvariant()
    $built = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    Set-Content -LiteralPath "$Binary.receipt" -Encoding ascii -ErrorAction Stop -Value "commit $Commit", "built $built", "sha256 $sum"
    Write-Output "receipt: $Binary built $built from $Commit, sha256 $sum"
}

# The copy a package takes must be the build of $Commit.
function Test-Receipt([string]$Copy, [string]$Receipt, [string]$Commit) {
    if (-not (Test-Path -LiteralPath $Receipt -PathType Leaf)) { throw "receipt: no receipt at $Receipt; build again" }
    $fields = @{}
    foreach ($line in Get-Content -LiteralPath $Receipt -ErrorAction Stop) {
        $key, $value = $line -split ' ', 2
        $fields[$key] = $value
    }
    $have = (Get-FileHash $Copy -Algorithm SHA256 -ErrorAction Stop).Hash.ToLowerInvariant()
    if ($fields['commit'] -ne $Commit) { throw "receipt: $Receipt is the build of $($fields['commit']), built $($fields['built']), not of $Commit; build again" }
    if (-not $fields['sha256'] -or $have -ne $fields['sha256']) { throw "receipt: $Copy has sha256 $have, not the $($fields['sha256']) $Receipt records" }
    Write-Output "receipt: $Copy sha256 $have is the build of $($fields['commit']), built $($fields['built'])"
}
