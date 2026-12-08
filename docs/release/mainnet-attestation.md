# Mainnet release attestation and GO / NO-GO gate (#39)

The `scripts/mainnet-gate.py` validator rejects all missing, empty, malformed, stale or inconsistent evidence records. The intentionally incomplete `release/mainnet-evidence.template.json` must always produce a **NO-GO**. It is **not a valid approval**.

| Required approval | Trusted source |
| --- | --- |
| Independent security audit | Detached valid OpenPGP signature, report scope and zero outstanding critical/high findings, matched to the exact final source/Wasm (validated additionally by `verify-audit-attestation.ps1`) |
| Governance | Quorum policy and signed independent governance approval, with authenticated reviewer identity |
| Reproducible build | Matching independent environment rebuild, exact source/lock/Wasm digest, reviewed SBOM and authentic signed release provenance |
| Testnet | Operator replay with fresh contract/deployment transactions, signer checks and timestamped incident drills on the identical source/Wasm |
| Legal / compliance | Authorized legal signer's affirmative dated decision and rationale |
| Treasury | Authorized treasury signer's affirmative dated budget/financial-control decision and fee cap |
| Resource / cost | Real RPC Testnet simulation with ledger footprint and fee estimate, independently approved before Mainnet |
| Rollback / incident | Named responder, emergency procedure, successful recorded rehearsal and no forced state migration |
| Backend and frontend | Client-specific approval that each application binds the exact expected Wasm hash and verified contract ID |

Run `python3 scripts/mainnet-gate.py --file release/mainnet-evidence.template.json` to see the deliberately failing candidate; CI tests that this template fails, even when other security checks pass. A populated, separately reviewed evidence JSON must pass this validator, and `verify-release.ps1 -Network mainnet` must independently verify the OpenPGP audit signature, exact manifest source/digest, immutability, checksum-verified build, cryptographic release provenance, current actual network, and approved transaction fee.

**Machine schema checks are not cryptographic verification.** The validator cannot prove that linked HTTPS pages represent genuine legal decisions or that humans are independent; named release custodians must verify those identities and signatures out of band. Never self-approve. Uploading missing signatures, altering the evidence file or resetting the testnet release manifest must not turn the gate green by assumption.

No source changes in this PR deploy Mainnet, issue a release signature, or represent an independent review, external approval or live incident drill. Those items must be completed by authorized humans before the issue is genuinely closeable for production.

A complete Mainnet evidence JSON must reference both a validated public Testnet deployment record and a separately validated five-drill record for the exact candidate source and Wasm hash. Their machine validators are `scripts/validate_testnet_evidence.py --kind deployment` and `--kind incident-drills`; independent operator signatures, blockchain readbacks, and cross-repo frontend/backend verification are mandatory additional checks.

## Cryptographically verified role sign-offs

The candidate must supply **six separate human-signed detached OpenPGP approvals**, not just working HTTPS URLs, with exact source and Wasm identities:

- `release/trusted-signers.json`: JSON object `{"fingerprints":{"governance":"<40-or-64-digit-upper-hex-fingerprint>","legal":"...","treasury":"...","cost":"...","rollback":"...","release":"..."}}`; this must be approved in a protected branch and every identity verified out of band.
- `release/approvals/<role>.json` plus its detached `.json.asc`: signed JSON with `role`, `network: "mainnet"`, `decision: "GO"`, `source_commit`, `wasm_sha256`, `signer`, `signer_fingerprint`, and `approved_utc` (UTC ISO timestamp). The signer's name must match the release evidence, and the signature fingerprint must match the trusted public key.
- `release/mainnet-evidence.json` must include `release_owner` in addition to the nine evidence sections and exact SHA-256/source commit. The release owner and governance reviewer must be different.
- `release/evidence/testnet-deployment.json` and `release/evidence/testnet-incident-drills.json` must pass the deployment/drill validators against the **same** commit/Wasm digest as the audited release manifest.

Run `python3 scripts/verify_approvals.py --record release/mainnet-evidence.json --trusted release/trusted-signers.json --directory release/approvals`. This validates genuine detached signatures with the local GPG trust store; do not create placeholder signatures, self-approve or import a new public key based only on the approval JSON. The operator must independently establish the real identity and fingerprint of each signer. Mainnet release verification now requires these proof files and the two validated Testnet records, as well as the pre-existing independent audit signature.

None of these approvals has been provided or claimed in this PR. The Mainnet gate must continue to say **NO-GO**.
