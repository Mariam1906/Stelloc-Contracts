# Independent Testnet operator procedure (#37)

**Network: Test SDF Network ; September 2015.** This is a reproducible operator runbook, not a claim that a fresh deployment happened for this contribution. The historical [Testnet records](../deployments/testnet.md) refer to earlier artifacts and cannot validate a changed code hash.

## Prerequisites

1. Use an isolated clean checkout at a named commit. Obtain the pinned Rust 1.100.1 and checksum-verified Stellar CLI 30.0.1. Build and verify the exact WASM and provenance via [reproducible-provenance.md](reproducible-provenance.md).
2. Add or verify the `testnet` alias and its canonical passphrase with `stellar network ls --long`. Abort if it points at Mainnet. Never publish seed phrases, private keys, environment-secret values, signed envelopes or privileged API tokens.
3. Create a new *Testnet-only* wallet identity with `stellar keys generate stelloc-testnet-deployer --secure-store`. Check the public address with `stellar keys public-key stelloc-testnet-deployer`, and fund that public address using Testnet Friendbot. Keep the signing alias local.
4. Identify distinct **public** bootstrap, governance signer, owner, approver, recipient and refund addresses; maintain the quorum independently. Coordinate real signer approvals through their wallets, not mocked authorizations.

## Upload and deploy

```sh
stellar contract deploy --wasm target/wasm32v1-none/release/stelloc_contracts.wasm --source-account stelloc-testnet-deployer --network testnet --alias stelloc-vault-testnet
stellar contract fetch --id <DEPLOYED_CONTRACT_ID> --network testnet --out-file target/deployed-testnet.wasm
sha256sum target/deployed-testnet.wasm
stellar contract invoke --id <DEPLOYED_CONTRACT_ID> --source-account stelloc-testnet-deployer --network testnet -- initialize --admin <TESTNET_ADMIN_G_ADDRESS>
```

**Do not use the older standalone `set_token_allowed` call as a shortcut.** Configure the initial governance set with consent of all new signers, then schedule token admission with a quorum. Advance the required timelock and apply token admission with a fresh quorum. Ensure the admitted Testnet token implements the approved Soroban token interface; never use production treasury funds or addresses for the rehearsal.

For each changing method, inspect the current ABI (`stellar contract invoke --help` with `--id`) and collect signer approvals from the exact authorized addresses. The deployment path also requires an independent reviewer to cross-check ledger records. The new contract is **immutable**; redeployment yields a new contract ID.

## Smoke test and public record

- Confirm initialization, governance threshold and allowed-token state via getter calls.
- Run the zero-balance `create_allocation` smoke test with a permitted recipient, positive per-payment limit, distinct owner/approver and future expiry. Inspect the allocation's on-chain owner, token, refund destination and limit fields. This is a state write; only proceed with authorized signatures.
- Query `stellar events --network testnet --start-ledger <DEPLOY_LEDGER> --id <DEPLOYED_CONTRACT_ID> --output json`. Cross-check the `AllocationCreated` event, ledger and transaction with Stellar Lab/explorer.
- Optional funded rehearsal uses only minimal disposable Testnet tokens to prove deposit, request, independent approval, settlement and expiry refund; verify custody conservation at each step.
- Fetch deployed WASM and check the exact SHA-256 against the CI provenance, independent build and approved release record. Compare all related public transaction hashes in the explorer.
- Publish a **sanitized** `docs/deployments/testnet-YYYY-MM-DD.md` record containing source SHA, artifact hash, contract ID, public account addresses, UTC timestamps, deployed Wasm and initialization transaction IDs, ledger numbers, smoke and event result, and independent operator signature or public PR approval.

## Safe failure and redeployment

If any hash, signer, initialization, token authorization or readback is wrong: **stop**. Do not modify the old contract, transfer liabilities or claim Mainnet readiness. Deploy a new isolated candidate only after corrective review. Restore backend/frontend routing to the previous approved contract ID, but note that this restores **routing only**; it cannot reverse on-chain payments. Monitor and reconcile balances locked on old vaults until expiry/refund or authorized settlement.

Operator reproducibility for this exact branch, contract ID and hash is **PENDING** until a separate person executes and submits the public record.

## Machine-check public deployment evidence

After a real independent operator has captured the deployed digest, network details and transaction hashes, create a **new** public JSON record with `kind: "deployment"`, canonical `network_passphrase`, `source_commit`, `wasm_sha256`, `deployed_wasm_sha256`, `contract_id`, `recorded_utc`, `public_evidence_url`, `operator`, `independent_observer`, `upload_tx`, `deploy_tx`, `initialize_tx`, `smoke_tx`, `deployer_public_key`, `deployment_ledger`, and four booleans `governance_initialized`, `token_policy_verified`, `allocation_readback_matches`, `allocation_event_verified`.

Run `python3 scripts/validate_testnet_evidence.py --file docs/deployments/deployment-YYYY-MM-DD.json --kind deployment --source <COMMIT> --wasm-sha256 <WASM_SHA256>`. The machine gate checks formatting, consistency and missing fields, not the truth of the on-chain records. A second human must verify all hashes and event/transaction links on Testnet. None are provided for this contribution.
