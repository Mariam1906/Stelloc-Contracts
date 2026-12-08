# Testnet incident and recovery rehearsal (#38)

**Status: NOT EXECUTED for this release candidate.** This checklist specifies an objectively verifiable funded Testnet drill. A repository test is not an on-chain incident drill.

## Accountable roles

- Incident commander: named maintainer in the drill record; owns stop/go, communications and severity.
- Quorum operators: distinct authorized governance addresses; carry out pause, role/key rotation and policy correction.
- Treasury verifier: independently checks before/after token balances, payment reservations and fixed refund destination.
- Backend/indexer operator: records cursor and event mismatches and reconciles ledger data.
- Independent observer: records UTC timestamps and restoration evidence, cannot be the sole acting quorum signer.

## Five required realistic exercises

| Drill | Stimulus | Non-negotiable evidence |
| --- | --- | --- |
| Global pause | Quorum signs emergency pause while a valid payment is pending | Confirm new funding and settlement blocked; public pause and unpause transaction hashes; restricted operations restored only after quorum unpause |
| Compromised signer | Designate a Testnet signer as compromised and rotate governance/role epoch | Old authorization rejected, new signer explicitly consents, pending stale payment cannot execute, fund and refund destinations unchanged |
| Bad configuration | Attempt to admit a disallowed Testnet token or forbidden recipient | Rejected changes, scheduled policy delay upheld, signer set and token allowlist unchanged until valid correction |
| Reconciliation mismatch | Corrupt a separate *test indexer fixture* (never chain state) or rewind its cursor | Divergence detected, source events replayed, balances recomputed, no unauthorized transfer or duplicate settlement |
| Expiry refund | Fund a minimal Testnet allocation, advance ledger past expiry and trigger recovery while paused | Recovery goes **only** to precommitted refund address; exact before/after token balances; replay rejected |

Each row must record the contract ID, chain network, source commit, Wasm digest, initiating transaction, UTC start, first detection, containment, repair, UTC recovery and verification, responsible addresses, event IDs, screenshots/links and residual risk. Derive **MTTD and MTTR from actual UTC timestamps**, never guessed or copied from unit tests. Document incomplete exercises and remaining loss exposures.

## Safety and rollback

Do not use production private keys, ordinary user deposits or real treasury funds in drills. If a guard behaves unexpectedly, cease further state-changing activity, preserve forensic evidence and use the old approved application routing if necessary. A contract pause does not overwrite past ledger entries; reopening an old contract address does not transfer locked tokens. Preserve the immutable refund path.

Template record: `docs/deployments/incidents-YYYY-MM-DD.json`. Human observers must sign or publicly approve the record. The release gate requires an exact-commit drill record: missing or stale values always produce **NO-GO**.

## Machine-check exercise records

After completing the actual funded Testnet exercises, record the five scenario IDs `emergency-pause`, `compromised-signer`, `bad-configuration`, `reconciliation-mismatch` and `expiry-refund` as `drills[]` in a JSON record with `kind: "incident-drills"` and the common Testnet deployment identity fields. Each must include `start_utc`, `detected_utc`, `contained_utc`, `recovered_utc`, `initiating_tx`, `recovery_tx`, `evidence_url`, `result: "PASS"`, `funds_conserved: true`, `authorization_verified: true`, `residual_risk`, and exact `mttd_seconds` and `mttr_seconds` calculated from timestamps.

Run `python3 scripts/validate_testnet_evidence.py --file docs/deployments/incidents-YYYY-MM-DD.json --kind incident-drills --source <COMMIT> --wasm-sha256 <WASM_SHA256>` and obtain the independent observer's signed review of real ledger evidence. The validator rejects missing scenarios, mismatched hashes/clock calculations and failed authorization/conservation checks. **It cannot prove that any drill ran; all five still require a real Testnet rehearsal.**
