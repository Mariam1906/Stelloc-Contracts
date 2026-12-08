# Reproducible WASM provenance (#36)

This repository now builds an **unsigned candidate** attestation and a deterministic CycloneDX 1.5 inventory from the exact `Cargo.lock`, then checks the WASM, commit, lock hash and SBOM. Release packaging is evidence, **not** an audit or Mainnet clearance.

## Candidate build

From a clean checkout on a pinned Rust 1.100.1 + Stellar CLI 30.0.1 environment:

```sh
cargo test --locked
stellar contract build --locked
python3 scripts/provenance.py --wasm target/wasm32v1-none/release/stelloc_contracts.wasm --out artifacts/provenance.json --sbom artifacts/sbom.cdx.json
python3 scripts/provenance.py --verify --wasm target/wasm32v1-none/release/stelloc_contracts.wasm --out artifacts/provenance.json --sbom artifacts/sbom.cdx.json
sha256sum target/wasm32v1-none/release/stelloc_contracts.wasm
```

The GitHub Actions candidate artifact contains the built WASM, metadata and SBOM; it is intentionally labeled *unreviewed* and retained for 90 days. The SHA-256 binds actual bytes, not deployment authority. The lockfile SBOM is a dependency inventory rather than a license/security certification. GitHub Actions attestation is separately issued by `actions/attest-build-provenance` for the artifact digest; the workflow cannot supply another operator's signature.

## Independent reproduction gate

A second operator, on another machine, must check out the **same full commit**, use the pinned toolchain and locked dependency graph, build using the same `stellar contract build --locked` command, independently SHA-256 the artifact, and compare with the published candidate digest. Both operators record their identity, UTC time, execution environment, commit and complete matching digests in `docs/deployments/rebuild-YYYY-MM-DD.md`.

Do not record a matching independent build or call an artifact "signed release" based solely on the first CI run. Genuine cryptographic release signing requires an authorized release identity and a verifiable signature with public-key provenance. Both **backend and frontend** must pin the expected network, contract ID and exact candidate WASM SHA-256 as part of the release cutover, with independent code review of each client repository; this contracts PR does not write into their repositories.

## Verify after deployment

Before initializing or routing traffic, fetch the deployed WASM by contract ID, hash it with SHA-256, compare against this recorded manifest, and confirm the deployed contract's own source-hash record and application configuration. An incorrect digest is a mandatory deployment abort. Historical `release/manifest.json` is not automatically updated by this feature branch and cannot attest a newly built artifact.

Required independent evidence: **PENDING**; no external signature, independent machine rebuild or synchronized client hash has been claimed.
