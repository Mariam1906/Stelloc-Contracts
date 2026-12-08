# Supply-chain and branch-protection release controls (#35)

The automated contract assurance workflow is mandatory for PR review. It contains jobs with these exact check names:

- `verify`: formatting, strict Clippy, Rust tests, locked/pinned Wasm build, immutable-policy check, Wasm module inspection, native-host budget gates, exact artifact and CycloneDX SBOM generation;
- `dependency-audit`: expiry-checked advisory exemptions, checksum-pinned Cargo.lock dependency graph, cargo-audit, cargo-deny license and sources enforcement;
- `secret-scan`: SHA-256-pinned Gitleaks full Git-history scan, with a redacted, retained finding artifact;
- `audit-fixtures`: verifiable audit-trail fixtures and explicit Mainnet NO-GO template test;
- `mutation-tests`: four financial-security bypass mutants must be killed;
- `fuzz-invariants`: deterministic budget and state invariant fuzz cases.

- `independent-rebuild`: second clean runner must build byte-identical Wasm from the same commit and retain exact SHA comparisons.

Each job exits nonzero when its guard fails. CI retains candidate Wasm, SBOM and provenance for **90 days** and Gitleaks' redacted report for 90 days; the GitHub Actions run and log remain separately subject to repository retention settings. Prefer uploaded public attestations over screenshot-only records.

## GitHub repository setting required (not changed by this PR)

To **actually prevent an unverified merge**, an administrator of `Stellocation/Stelloc-Contracts` must establish a branch ruleset on `main` that requires all seven exact check contexts above, disallows bypasses and force-pushes, requires at least one independent code-review approval, and prohibits merging stale heads. Require Code Owners/security review for changes to `.github/workflows`, `security/advisory-exceptions.json`, `.cargo/audit.toml`, `deny.toml`, `scripts` and `release`.

This contributor's GitHub App does **not** have repository administration permission to create or update a ruleset. Adding CI jobs alone does not enforce mandatory merge checks. **Ruleset configuration is PENDING.** A human maintainer must verify enforcement in the GitHub Settings UI before marking #35 complete.

## Advisory exemptions and license scanning

`security/advisory-exceptions.json` records narrowly scoped Soroban host-only RustSec allowances with evidence, a named policy owner, approval context, and an explicit date. `security-gate.py` compares exact IDs with `.cargo/audit.toml`, rejects missing metadata and any expired or more-than-90-day exception, and checks cargo registry lockfile SHA-256. The two existing allowances expire on **2027-01-31** and must be independently re-reviewed or removed no later than that date. This is not a waiver of an independent Mainnet security audit.

`cargo deny --locked check licenses sources` runs separately against the locked dependency graph with an explicit SPDX license allowlist and source allowlist. A previously unapproved license or unknown Git dependency fails that job. The CI command will not quietly suppress failures with `continue-on-error`.

The Gitleaks binary is pinned to v8.24.3 and its published Linux archive SHA-256, and CI uses a full checkout to avoid missing historical exposures. Findings are redacted in retained logs/artifacts. A clean scan does not imply all possible secret formats were detected.

## Mandatory follow-up before closure

Maintain a release record with CI URL, head commit, artifact digest, signed build provenance URL, exception registry, date of independent supply-chain review, and proof of active upstream main-branch ruleset. The "all jobs green" result is necessary but **not sufficient** to assert branch protection is installed.
