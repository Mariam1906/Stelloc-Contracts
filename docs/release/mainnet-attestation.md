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
