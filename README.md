# Stelloc Contracts

**Soroban vault infrastructure for programmable, purpose-bound treasury spending on Stellar.**

Stelloc Contracts is the financial enforcement layer of Stelloc. It holds Stellar tokens in a vault and accounts for them through named allocations. Each allocation commits to an owner, a separate approver, permitted recipients, a payment limit, a ledger expiry and an immutable refund destination. Requester and approver keys can be rotated only by threshold governance; the original refund destination remains fixed.

## What the contracts solve

A transfer to an ordinary treasury account does not inherently restrict how the recipient spends the funds. Grant providers, organisations and departmental finance teams must otherwise depend on administrative controls and retrospective audits. Stelloc encodes spending conditions in the vault so that a payment must satisfy the committed policy before tokens can settle.

## On-chain guarantees and boundaries

| Mechanism | Enforcement |
| --- | --- |
| Allocation accounting | Deposits credit the balance and funded counter of each allocation; pending payments reserve funds. |
| Recipient restrictions | Exact recipient allowlist matching rejects duplicates and self-payments; jointly authorized updates are timelocked and blocked while payments are reserved. |
| Independent approval | A prospective, bounded multi-approver quorum is captured per request; distinct votes count once and requesters cannot approve themselves. |
| Spending policy | The vault checks limits, unreserved budget, current policy, approval quorum and high-value timelocks before settlement. |
| Expiry recovery | Remaining funds return only to the precommitted refund destination. |
| Token admission | Threshold governance controls scheduled token admission, role recovery, local allocation pause, and global emergency pause; no governance key can withdraw allocation funds. |
| Auditability | Contract events provide public evidence of allocation and payment activity. |

These controls do not prove the real-world purpose of a recipient's subsequent spending. They enforce the on-chain policy, not off-chain invoices or legal compliance.

## Why this matters to Stellar

Stelloc applies Soroban's programmable authorization and token interfaces to grant disbursement, restricted budgets and organisational finance. It demonstrates a reusable vault pattern in which application services cannot override financial policy, while Stellar provides settlement and public transaction evidence.

## Contract state model

The StellocVault uses persistent storage for allocations, payments, accounting, approval snapshots, pending policy changes, allowed-token records, role epochs and lifecycle states, and instance storage for bootstrap authorization, threshold governance and next payment ID. Storage access renews TTL using configured thresholds.

| Record | Fields |
| --- | --- |
| AllocationPolicy | ID, owner, approver, refund address, token, per-payment limit, expiry ledger, allowed recipients |
| Allocation | Policy fields plus current balance |
| Payment | ID, allocation ID, recipient, amount, 32-byte reference, approved and executed flags |

The limit is per payment, not cumulative. Payment requests carry a role epoch and cannot execute after an allocation role rotation. Requests reserve uncommitted allocation funds; execution atomically consumes the reservation and transfers tokens. Role rotation invalidates previous payment epochs and releases old reservations. The reference can associate external evidence but does not validate invoices.

## Authorization and lifecycle

| Operation | Authorization and conditions |
| --- | --- |
| initialize | One-time bootstrap key; **cannot change token policy alone** |
| configure_governance | Bootstrap key plus consent of every initial signer; minimum threshold 2 |
| schedule_token_change / set_token_allowed | Threshold of distinct active governance signers; minimum 10-ledger delay before applying |
| rotate_governance | Old threshold plus consent of all new signers |
| rotate_allocation_roles | Threshold governance and acceptance by both replacement roles; invalidates pending payment epochs |
| pause_allocation / resume_allocation | Threshold governance; allocation-local pause disables funding and settlement |
| emergency_pause / emergency_unpause | Threshold governance; global emergency pause blocks new funding/payments while preserving fixed-destination expiry refunds |
| get_allocation_state / sync_allocation_state | Reads effective lifecycle; keeper sync emits expiry state event |
| close_allocation | Owner, zero balance, valid transition |
| create_allocation | Owner; unique ID, approved token, positive limit, future expiry, 1–50 distinct permitted recipients and separate approver |
| deposit | Depositor; positive amount, unexpired allocation |
| request_payment | Owner; valid recipient, amount, balance and expiry |
| approve_payment / approve_payment_by | Single designated approver or distinct eligible multi-party signers; policies are frozen per request |
| execute_payment | Approved, unexecuted request; current policy checks |
| reclaim_expired | Expired allocation, positive balance; fixed refund destination even during emergency pause |

At the expiry ledger itself spending remains possible; reclaim is available only after that ledger. Execution deducts the balance, marks the request executed and transfers tokens in the same invocation. Repeat execution is rejected.

## Contract events

AllocationCreated records the policy; FundsDeposited records funding; PaymentRequested, PaymentApproved and PaymentExecuted record the payment lifecycle; FundsReclaimed records the refund; TokenPolicyChanged records token admission decisions. The backend consumes these events for audit views.

## Threat model and limitations

Governance has no exposed withdrawal or upgrade operation. A quorum may schedule **future token admission**, rotate roles/signers, or pause/resume active allocations and the global vault; neither governance nor rotating roles can redirect a committed refund. The vault relies on reviewed token contracts and Stellar authorization. Distinct addresses do not prove distinct people; organisations must manage signer identities. The contract cannot verify delivery of goods or restrict a recipient's subsequent spending. Do not publish sensitive invoice or personal information on-chain.

The Rust source contains unit tests alongside the implementation. Run the locked suite and release verification below. The documented December 6 rehearsal is isolated from the original Testnet vault; do not change application configuration without approved cutover. Independent review remains mandatory before Mainnet.

## Additional contract controls (issues #15–#19)

The current contributor candidate extends the upstream multi-party governance and allocation lifecycle with explicit five-part accounting (`funded`, `reserved`, `approved`, `spent`, `refunded`), bounded and replaceable recipient rules, versioned per-payment approval quorums, policy/high-value ledger delays, and a **global governance-quorum emergency pause**. Local allocation pause/resume remains separate.

**Integration:** `set_token_allowed(token, allowed, approvals)` now requires an earlier `schedule_token_change(token, allowed, approvals)` and at least 10 ledger advances. Clients must update to use scheduled token changes and the new approval/cancellation entry points. Existing deployments are unaffected; neither an old Wasm hash nor an old security review covers these proposed changes.

See [the combined budget/quorum/timelock/pause design](docs/security/budget-quorum-timelock-pause.md) and the [upstream allocation lifecycle and role-rotation model](docs/security/allocation-lifecycle-and-key-recovery.md). **Candidate changes are not independently audited and are not authorized for Mainnet deployment.**

## Architecture and repositories

| Repository | Responsibility |
| --- | --- |
| [Stelloc-Frontend](https://github.com/Stellocation/Stelloc-Frontend) | Dashboard, user interaction and wallet signing |
| [Stelloc-Backend](https://github.com/Stellocation/Stelloc-Backend) | Organisation metadata, unsigned transaction preparation, relay and event indexing |
| [Stelloc-Contracts](https://github.com/Stellocation/Stelloc-Contracts) | On-chain allocation policy, balances, approval and settlement |

The dashboard requests unsigned transaction XDR from the API; the wallet signs it and the API can relay the signed envelope to Stellar RPC. The Soroban vault enforces policy and emits events, which the backend indexes for audit views. Off-chain records do not override on-chain balances or permissions.

## Project status and evidence

Development and evaluation are Testnet-first. The contracts repository records an initial deployment and a subsequent isolated rehearsal on December 6, 2026. The latter verified a zero-balance allocation and matching event without moving tokens. See the [public deployment record](https://github.com/Stellocation/Stelloc-Contracts/blob/main/docs/deployments/testnet.md). Mainnet remains blocked pending independent security review and operational sign-offs; the rehearsal is not evidence of production readiness.

## Repository structure and tooling

- `src/lib.rs`: vault implementation, public interface and unit tests.
- `Cargo.toml`: Rust 2021 crate, Soroban SDK dependency and release profile.
- `rust-toolchain.toml`: pinned Rust toolchain.
- `release/manifest.json`: release verification metadata.
- `scripts/`: release verification tooling.
- `docs/`: deployment records and independent security review scope.

Clone with `git clone https://github.com/Stellocation/Stelloc-Contracts.git` and enter the directory. Install Rust through rustup and use the Stellar CLI version specified by the release manifest. Run the locked tests below; use the release verification procedure for reproducible Wasm builds and deployment.

## MVP lifecycle

1. An owner creates an allocation and deposits a Stellar token into the vault.
2. The owner requests a payment to an approved recipient.
3. The allocation's approver approves that exact request.
4. Anyone may execute the approved request; the vault transfers the token and
   creates an immutable event trail.
5. After expiry, anyone may trigger return of the remaining balance to the
   policy's precommitted refund address.

This repository is the authority for allocation balances and payment rules.
The backend indexes events and supplies application data; the frontend creates
and signs user transactions. Neither can bypass the contract's rules.

## Current public interface

- `initialize`: establishes the one-time vault administrator.
- `set_token_allowed` and `is_token_allowed`: govern which reviewed token
  contracts may back new allocations.
- `create_allocation`: accepts one typed policy containing the owner,
  independent approver, refund address, allowlisted token, 1–50 recipients,
  limit, and future ledger expiry.
- `deposit`: transfers tokens into the vault and credits its allocation.
- `request_payment`, `approve_payment`, and `execute_payment`: enforce the
  request → approval → settlement lifecycle.
- `get_allocation` and `get_payment`: expose the current on-chain records.
- `reclaim_expired`: atomically returns the complete unspent balance to the
  immutable refund address after expiry.

A single bootstrap administrator cannot change token policy after initialization. A threshold quorum may pause an allocation and rotate requester/approver keys, but it cannot move funds, redirect the immutable refund address or upgrade Wasm.

## Local development

```sh
cargo test --locked
```

The release toolchain, CLI download and expected Wasm digest are pinned in
[`release/manifest.json`](release/manifest.json). Run the same fail-closed
verification used by CI before a deployment:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File `
  scripts/verify-release.ps1 -Network testnet -RequireClean
```

Use the [Testnet rehearsal playbook](docs/testnet-deployment.md) for test
deployments and the gated [Mainnet checklist](docs/mainnet-deployment.md) for a
production release decision. Public Testnet transaction, contract, artifact
and event evidence is recorded in
[`docs/deployments/testnet.md`](docs/deployments/testnet.md). Never use or
record production treasury keys during development.

## Threshold governance, emergency rotation and lifecycle candidate

This contributor candidate introduces 2+-signer threshold approvals, governance signer rotation, quorum-authorized owner/approver replacement, invalidation of pre-rotation unexecuted payment requests, allocation pause/resume and explicit `Created → Configured → Funded → Active → Paused/Expired → Closed/Refunded` lifecycle states.

**Breaking ABI:** `set_token_allowed` now accepts `approvals: Vec<Address>`; setup also requires `configure_governance` before token admission. Existing Testnet deployments keep their old ABI and **are not automatically upgraded**. The current pinned `release/manifest.json` belongs to an older frozen candidate; it is **not** a signed artifact for this change.

For the security model and incident procedures, see [threat model](docs/security/allocation-vault-threat-model.md), [key recovery and lifecycle](docs/security/allocation-lifecycle-and-key-recovery.md), and [external audit gate](docs/security/independent-audit-gate.md). A passing mutable-candidate CI build does not authorize Mainnet or replace an independent audit. The Mainnet release verification script requires an OpenPGP-signed review attestation matching the frozen source and Wasm, plus independent human reviewer verification.

## Versioned events, audit commitments and invariant tests

The contract preserves existing events and emits additive [versioned audit events](docs/events/v1.md) with on-chain hash-chain checkpoints. [Evidence privacy rules and limitations](docs/security/audit-evidence-privacy.md) explain how 32-byte off-chain evidence commitments must be constructed and why arbitrary plaintext cannot be verified cryptographically by the contract. [Test coverage and seeded invariants](docs/testing/contract-test-matrix.md) cover conservation of funds, double-spend prevention, rejection paths, and reproducible random action sequences. The [offline decoder fixture](fixtures/audit-v1.json) can be checked with `python3 scripts/verify_audit.py fixtures/audit-v1.json`.

**Release warning:** these are contributor changes, not a new frozen or audited Mainnet artifact. Existing deployments are not transparently upgraded by a source change.

## Security review

Read [SECURITY.md](SECURITY.md) before reporting a vulnerability. The **historical** frozen independent-review target, trust model and review questions are in
[`docs/security/review-scope.md`](docs/security/review-scope.md). The maintainer
self-review does not satisfy the independent Mainnet gate: issue #4 remains
blocked until a separate reviewer signs the completed report and all critical
or high findings are resolved and retested.

## Authorization, immutability, adversarial tests and resource gates (#30–#34)

This development branch strengthens the contract assurance suite without adding a privileged Wasm upgrade entry point. The vault's [immutable governance and opt-in replacement policy](docs/security/immutable-upgrade-governance.md) forbids silent upgrades, preserves old allocation obligations and requires an independently signed release decision. No independent sign-off is claimed and Mainnet remains **NO-GO**.

Security-focused [authorization scenarios and mutation coverage](docs/testing/adversarial-mutation.md) exercise exact signer/contract/argument grants, missing quorum members, requester/approver separation and independent recipient-rule approval. The CI mutation gate intentionally neutralizes four high-risk guards in isolated copies and requires the specific Rust tests to catch each bypass; a compilation error never counts as success.

The [reproducible resource gate](docs/testing/resource-benchmarks.md) samples Soroban native-host CPU and memory for six operations and bounds compiled Wasm size. **These are not RPC resource fees**: actual ledger reads/writes, transaction size, rent and costs need live Testnet simulation of the exact candidate and separate recorded evidence. Current `release/manifest.json` is historical and must not be mistaken for approval of the new code.

## Release supply-chain and Testnet assurance (#35–#39)

The [security supply-chain gate](scripts/security-gate.py) verifies locked dependency integrity and time-bounded exception policy, while CI runs RustSec, license/source auditing, history secret scanning, formatting/Clippy, regression tests and Wasm checks. Read the [provenance and independent rebuild procedure](docs/release/reproducible-provenance.md), [Testnet operator runbook](docs/release/testnet-operator-runbook.md), [incident drill matrix](docs/release/incident-rehearsal.md), and [Mainnet release attestation rules](docs/release/mainnet-attestation.md).

**No release authority is implied by CI.** The candidate provenance and CycloneDX SBOM remain unsigned until a trusted release signer attests to them. Testnet rehearsals, independent rebuild, legal and treasury sign-off, application hash verification and the external audit are separate required evidence. Mainnet remains **NO-GO**.

## Contributing

Contributions are welcome. Choose an issue in this repository, discuss scope with maintainers, fork the repository and create a focused branch. Run the quality commands above before opening a pull request. Include a summary, test evidence and any integration or configuration impact. Never commit secrets, wallet keys or production credentials. Report suspected vulnerabilities privately to the maintainers rather than publishing exploit details.

## License

See [LICENSE](LICENSE) for the repository's Apache 2.0 license.

Maintained by [Stellocation](https://github.com/Stellocation).
