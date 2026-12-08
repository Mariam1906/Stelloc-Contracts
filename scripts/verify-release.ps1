[CmdletBinding()]
param(
    [ValidateSet("testnet", "mainnet")]
    [string]$Network = "testnet",

    [switch]$RequireClean
)

$ErrorActionPreference = "Stop"
$repositoryRoot = Split-Path -Parent $PSScriptRoot
Push-Location $repositoryRoot

try {
    $manifest = Get-Content -LiteralPath "release/manifest.json" -Raw | ConvertFrom-Json
    $expectedPassphrases = @{
        testnet = "Test SDF Network ; September 2015"
        mainnet = "Public Global Stellar Network ; September 2015"
    }

    git cat-file -e "$($manifest.source_commit)^{commit}"
    if ($LASTEXITCODE -ne 0) {
        throw "Manifest source commit $($manifest.source_commit) is not available in this checkout."
    }

    git merge-base --is-ancestor $manifest.source_commit HEAD
    if ($LASTEXITCODE -ne 0) {
        throw "Manifest source commit $($manifest.source_commit) is not an ancestor of HEAD."
    }

    git diff --quiet $manifest.source_commit -- Cargo.toml Cargo.lock rust-toolchain.toml src
    if ($LASTEXITCODE -ne 0) {
        throw "Contract build inputs differ from manifest source commit $($manifest.source_commit). Freeze a new review target."
    }

    $rustVersionOutput = (rustc --version | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $rustVersionOutput -notmatch "(?m)^rustc $([regex]::Escape($manifest.rust_version))\b") {
        throw "Expected Rust $($manifest.rust_version); received '$rustVersionOutput'."
    }

    $stellarVersionOutput = (stellar --version | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $stellarVersionOutput -notmatch "(?m)^stellar $([regex]::Escape($manifest.stellar_cli_version))\b") {
        throw "Expected Stellar CLI $($manifest.stellar_cli_version); received '$stellarVersionOutput'."
    }

    $networkConfiguration = stellar network ls --long | Out-String
    if ($LASTEXITCODE -ne 0) {
        throw "Unable to read Stellar CLI network configuration."
    }
    $networkPattern = "(?ms)^Name: $([regex]::Escape($Network))\r?\n.*?^Network passphrase: $([regex]::Escape($expectedPassphrases[$Network]))\r?$"
    if ($networkConfiguration -notmatch $networkPattern) {
        throw "The '$Network' alias is missing or its network passphrase is not the canonical value."
    }

    if ($RequireClean) {
        $trackedChanges = git status --porcelain --untracked-files=no
        if ($LASTEXITCODE -ne 0 -or $trackedChanges) {
            throw "Tracked working-tree changes exist. Commit or discard them before release verification."
        }
    }

    & "$PSScriptRoot/assert-no-secrets.ps1"
    if ($LASTEXITCODE -ne 0) {
        throw "Secret scan failed."
    }

    cargo fmt --all -- --check
    if ($LASTEXITCODE -ne 0) {
        throw "Rust formatting verification failed."
    }

    cargo clippy --all-targets --all-features --locked -- -D warnings
    if ($LASTEXITCODE -ne 0) {
        throw "Clippy security/static analysis failed."
    }

    cargo test --locked
    if ($LASTEXITCODE -ne 0) {
        throw "Contract tests failed."
    }

    stellar contract build --locked
    if ($LASTEXITCODE -ne 0) {
        throw "Contract build failed."
    }

    $artifactHash = (Get-FileHash -LiteralPath $manifest.wasm_path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($artifactHash -cne $manifest.wasm_sha256) {
        throw "Wasm hash mismatch. Expected $($manifest.wasm_sha256), received $artifactHash."
    }

    if ($Network -eq "mainnet") {
        # Complete artifact identity and release decision are separate gates.
        # An incomplete template is ALWAYS NO-GO; do not use CI success as approval.
        $evidencePath = Join-Path $repositoryRoot "release/mainnet-evidence.json"
        if (-not (Test-Path -LiteralPath $evidencePath)) {
            throw "NO-GO: missing release/mainnet-evidence.json with signed external approvals."
        }
        python3 "$PSScriptRoot/mainnet-gate.py" --file $evidencePath
        if ($LASTEXITCODE -ne 0) {
            throw "NO-GO: release attestation, cost, operations or applications do not match."
        }
        $trusted = Join-Path $repositoryRoot "release/trusted-signers.json"
        $approvals = Join-Path $repositoryRoot "release/approvals"
        if (-not (Test-Path -LiteralPath $trusted) -or -not (Test-Path -LiteralPath $approvals)) {
            throw "NO-GO: trusted public signer fingerprints and six detached release approvals are missing."
        }
        python3 "$PSScriptRoot/verify_approvals.py" --record $evidencePath --trusted $trusted --directory $approvals
        if ($LASTEXITCODE -ne 0) {
            throw "NO-GO: invalid independent legal, treasury, governance, cost, rollback or release signatures."
        }

        $testnetDeployment = Join-Path $repositoryRoot "release/evidence/testnet-deployment.json"
        $incidentDrills = Join-Path $repositoryRoot "release/evidence/testnet-incident-drills.json"
        if (-not (Test-Path -LiteralPath $testnetDeployment) -or -not (Test-Path -LiteralPath $incidentDrills)) {
            throw "NO-GO: matching Testnet deployment and incident drill records are missing."
        }
        python3 "$PSScriptRoot/validate_testnet_evidence.py" --file $testnetDeployment --kind deployment --source $manifest.source_commit --wasm-sha256 $artifactHash
        if ($LASTEXITCODE -ne 0) { throw "NO-GO: Testnet deployment evidence invalid." }
        python3 "$PSScriptRoot/validate_testnet_evidence.py" --file $incidentDrills --kind incident-drills --source $manifest.source_commit --wasm-sha256 $artifactHash
        if ($LASTEXITCODE -ne 0) { throw "NO-GO: Testnet incident rehearsal evidence invalid." }

        & "$PSScriptRoot/verify-audit-attestation.ps1" -ManifestPath "$repositoryRoot/release/manifest.json"
        if ($LASTEXITCODE -ne 0) {
            throw "NO-GO: independent audit attestation failed."
        }
    }

    [PSCustomObject]@{
        network = $Network
        network_passphrase = $expectedPassphrases[$Network]
        rust = $manifest.rust_version
        stellar_cli = $manifest.stellar_cli_version
        source_commit = $manifest.source_commit
        wasm_sha256 = $artifactHash
        result = "PASS"
    } | Format-List
}
finally {
    Pop-Location
}
