# Stelloc contract upgrade policy — immutable deployment (issues #32–#33)

**Candidate policy:** This version of StellocVault is deliberately **immutable**. No contract entry point invokes `Env::deployer().update_current_contract_wasm` and neither a bootstrap admin, governance quorum, backend, nor deployer has a post-deployment upgrade API through this contract. A future version requires a separate deployment and opt-in migration. Adding any upgrade entry point is a breaking security change, not an implicit administrative privilege.

## Authorities and review gates

| Decision | Authority | Evidence |
| --- | --- | --- |
| Current contract code upgrade | **Nobody via the current ABI** | Source review, compiled Wasm inspection and deployed Wasm hash |
| New-version proposal | Maintainer, subject to independent review | Versioned source, reproducible Wasm, diff of all financial and auth rules |
| New contract deployment | Named release owner and independent reviewer | Signatures, reproducible artifact, recorded Stellar transaction hashes |
| Application cutover | Authorized release operator **after review approval** | Public new/old contract IDs, rollback playbook, readiness evidence |
| Existing allocation funds | Fixed policy and actors on existing vault | On-chain balance and expiry refund evidence; **never silently migrated** |

There is no live-upgrade delay because upgrades are disabled. A **future opt-in migration** must provide a separately audited, on-chain time delay, holder authorization per allocation, preservation of recipients/limits/owner/approvers/refund destination, proof of complete token conservation, and bounded rollback. No system or operator may infer consent from an application configuration change. Existing pending payments, reservations, timelocks, role epochs and audit commitments remain tied to the old vault until formally resolved.

## Migration and recovery protocol

1. Freeze the exact old and proposed new Wasm hashes; obtain an independent review of each changed security invariant and a separate named release-owner sign-off.
2. Deploy a **new** contract ID without changing the old contract. Publish new version, network, code hash, release commit, audit scope, and initial governance addresses. All recorded authority and version values must be read back from the network.
3. Run realistic dry-run simulations on a test network: funded and empty allocations; pending/approved payments; expired and paused allocations; failed token transfers; compromised or rotated actors. Confirm no balances or permissions change in the old vault while preparing the new one.
4. Do not export or copy private state off-chain and do not use a privileged balance-sweep. Owners can finish authorized payments or use the old vault's fixed refund address after expiry; a new deposit to a new vault must be a **distinct explicitly authorized** on-chain action.
5. Change backend/frontend contract-ID routing only after a monitored cutover approval. If a problem occurs, revert the application routing to the old address. This rollback is **routing only**, not a rollback of settled token transfers or contract state.
6. Keep the old vault and its indexer available until all deposits, reservations, refunds and histories have been reconciled. Do not declare migration complete for locked funds.

**No current automatic state migration is implemented, because this contract has no upgrade hook or migration authority.** Consequently the issue #33 alternative is satisfied by rejecting upgrades, documenting opt-in replacement, and testing the immutability boundary; it does **not** certify a live state-transfer migration.

## Independent sign-off — pending

The required independent review has **not** been obtained or represented as signed. Prior to Mainnet, a reviewer outside the implementation team must approve the immutable policy, inspect the compiled Wasm for upgrade hooks, verify the exact deployed bytecode hash and sign a dated record in a separate release approval PR. No test or contributor approval substitutes for that decision.

| Field | Required entry before release |
| --- | --- |
| Independent reviewer identity | PENDING |
| Signed policy approval, UTC | PENDING |
| Reviewed source commit and Wasm SHA-256 | PENDING |
| Network and deployed old/new contract IDs | PENDING |
| Approval decision | **NO-GO** until completed |

Historical hashes in `release/manifest.json` identify a prior candidate, not a signature or deploy authority for this branch. Running the candidate CI does not grant Mainnet approval.
