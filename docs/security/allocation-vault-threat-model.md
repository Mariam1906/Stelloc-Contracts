# Allocation vault threat model — issues #10, #12–#14

**Version:** 1.0 (new governance/lifecycle candidate; pending independent review)  
**Source of truth:** `src/lib.rs`; update this file and the linked tests after any material ABI, role, token, upgrade, TTL, state or trust-boundary change.  
**Status:** Public summary only. Security-sensitive proof-of-concept details must be sent through private GitHub security advisories.

## Safe public summary

Stelloc is a Soroban vault for organization allocations. Its safety boundary is on-chain validation of a committed token, permitted recipients, independent requester/approver roles, per-payment limit, expiry and immutable refund destination. The current candidate requires a configured multi-party quorum for token admission, emergency pausing, signer replacement and role rotation. Rotating roles invalidates all pre-rotation unexecuted payment requests; token balances remain in their allocation and can be spent under replacement authorization or reclaimed to the originally committed address after expiry. It emits state-change and role-change events. No Mainnet audit attestation exists for this new candidate.

## Assets, principals and trust boundaries

| Asset / boundary | Trusted component | Adversary capability | Required invariant |
| --- | --- | --- | --- |
| Vault token balances | Soroban contract + admitted token implementation | Untrusted token, reentrancy/callback, unauthorized spender | Vault disburses only by approved execution or fixed expiry refund; arithmetic checked |
| Allocation authorization | Current on-chain requester and approver | Stolen role key, forged request, stale approval | Different addresses; each current signer must authorize; stale requests invalid after rotation |
| Global token allowlist | Threshold governance on chain | Stolen one governance key, fabricated/duplicated quorum | At least two distinct authorized signers on every critical change |
| Governance membership | Stored signers, threshold and version | Forged new membership, key loss, malicious rotation | Old quorum and all new signers consent, new threshold >= 2, no duplicates |
| Allocation status | Persistent state machine | Out-of-order invocations, expiry/pause races | Only explicit state transitions; no spend while paused/expired/closed/refunded |
| Refund destination | Immutable allocation policy | Compromised owner/approver/admin | Neither role rotation nor governance can replace the refund destination |
| Event provenance | Soroban ledger events | Forged off-chain audit or replayed indexing | Contract state advances atomically with event emission; backend must dedupe by transaction/event |
| TTL state / account keys | Stellar ledger durability + custodians | Archived entries, unavailable recovery quorum | Operators renew TTL; archivability and quorum loss remain documented operational risks |
| Off-chain API/UI | Wallet, backend, indexer | Compromised server or frontend | Off-chain processes cannot bypass contract checks; clients track exact ABI version |

**Trust boundaries:** user wallet → signed Soroban invocation → contract authorization tree; contract → allowlisted token client (untrusted token code); public events → backend indexer (untrusted freshness); organizational custodian → independently operated governance keys. The ledger establishes event ordering, not the real-world identity or independence of signers.

## Threats mapped to controls and tests

| ID | Scenario | Control | Unit test / further evidence | Residual risk |
| --- | --- | --- | --- | --- |
| G-01 | One key whitelists a malicious token | Governance must be configured first; quorum >= 2 | `bootstrap_rejects_duplicate_signers_and_single_key_quorums`, `governance_requires_independent_threshold_signers_and_consent` | Signers controlled by one real person still collude |
| G-02 | Duplicate/outsider approvals counted as quorum | Pairwise distinct validation and signer membership | `governance_requires_independent_threshold_signers_and_consent` | Contract-wallet auth policies must also be reviewed |
| G-03 | Compromised signer remains privileged after rotation | Old quorum plus new signer consent; old member removed | `governance_rotation_removes_the_old_signer_without_relying_on_it_again` | Rotation unavailable if old threshold lost |
| R-01 | Compromised requester submits more payments | Rotate owner with threshold, replacement actor consent | `roles_rotate_with_pending_requests_invalidated_and_refund_destination_unchanged` | Pending operations may front-run confirmed rotation |
| R-02 | Stale approved payment executes after role revocation | Bump per-allocation epoch; reject old request/approval | Same role-rotation test | Pre-confirmation race resolved by ledger order |
| R-03 | Role update changes refund destination | Rotation modifies owner/approver only | Same role-rotation test, precommitted refund test | Recovery of lost immutable refund key is not available |
| L-01 | Pause bypass by direct execution or deposit | `ensure_live` used by deposit, request, approval, execution | `pause_resume_expiry_and_reclaim_follow_the_lifecycle` | No autonomous pause from off-chain monitoring |
| L-02 | Illegal state changes or duplicate transitions | Explicit transition allowlist + stored-state check | `state_machine_rejects_every_transition_not_in_the_matrix` | State invariant depends on fixed Wasm |
| L-03 | Fund trapped after timeout or pause | Anyone can trigger expiry reclaim to original destination | `pause_resume_expiry_and_reclaim_follow_the_lifecycle`, original refund test | Lost refund key, archived allocation or malicious token may impair delivery |
| P-01 | Double execution / excessive payment | Approved/executed flags, token transfer atomically, fresh balance and policy checks | `approved_payment_moves_the_exact_amount_from_its_allocation_only`, deterministic amount matrix | Approved requests do not reserve funds; ordering matters |
| P-02 | Non-allowlisted recipients or unapproved tokens | Immutable recipient set, admission policy | Existing recipient and token tests | Allowlisted token itself may be defective |
| E-01 | Events interpreted as authorizations | Ledger events are evidence only, never authority | New state-change events plus backend tests (integration pending) | Indexer delay, RPC retention gaps |
| T-01 | Dormant entries archived; TTL edge | Extend instance/persistent TTL on access | `active_contract_and_allocation_state_receive_long_ttl` | Operational archival restoration needed |

## Security invariants and operating restrictions

1. Never allow token-policy change or governance/role mutation without the current threshold of **distinct valid signers**. The first bootstrap key does not have post-bootstrap override power.
2. Replacement role keys and governance keys explicitly authenticate their acceptance. Do not share seed phrases among purportedly independent governance actors.
3. Epoch changes make old unexecuted requests permanently ineligible. A pending request is **not reserved**; an operator must resubmit it under the new roles. Executed payments cannot be reversed by this contract.
4. Refund always goes to the *original* `refund_address`, not the replacement requester, approver or administrator. Never promise refund recovery when this destination is inaccessible.
5. Paused allocations may not accept deposits or settlements. After ledger expiry, refunds remain callable; no governance key is needed to invoke the fixed refund.
6. Contracts cannot self-trigger on ledger expiry. `get_allocation_state` derives `Expired`; `sync_allocation_state` or `reclaim_expired` persists the state and emits expiry events. An indexer must not invent on-chain events from derived status.
7. The lifecycle state machine and authorizations are critical Wasm changes. Existing Testnet deployment contract IDs and frozen release digests are **not** updated by this PR. A newly reviewed Wasm and coordinated backend/frontend ABI upgrade are mandatory before cutover.

## Review cadence

The maintainer reviews this model with an independent security reviewer at each security-related PR, after any privilege/token/state/API change, on discovery of a new relevant Soroban advisory, and before every Mainnet go/no-go. Keep a signed security review record referencing exact source commit and artifact digest. Re-review all mappings when tests or ABI change; annotate assumptions invalidated by findings. Every newly found security issue gets private advisory triage before public disclosure.

## Remaining review questions

- Verify Soroban authorization-tree behavior for two or more `Address::require_auth` calls and contract-account signers, using real adversarial auth tests beyond `mock_all_auths`.
- Verify token hook/reentrancy behavior, storage archival recovery and TTL on all newly introduced records.
- Validate role-rotation ordering around pending mempool requests, ledger expiry and token transfer failure rollback.
- Have an external reviewer independently reproduce Wasm and confirm no non-obvious state transition or authority bypass.

## Additional transfer and refund threat assessment — issues #20–#24

- **Unrecoverable refund destination:** a self-refund to this vault is rejected at allocation creation. A valid but lost wallet remains a permanent loss-of-access risk; immutable destinations are intentionally not overridable by governance.
- **Hostile SEP-41 token:** allowlisting checks callable `decimals()` and `balance()`, precision 0–18, and persists the approved decimals. Transfers verify exact ledger-unit deltas. These interface checks do not authenticate token semantics; governors must assess code, issuer controls, freeze risk, fees, and authorization scope.
- **Partial/nonstandard token transfer:** an external token may return without crediting the intended full amount. Post-transfer delta mismatches use a host-trapping `panic_with_error!` to force rollback, not a normal fallible return after side effects.
- **Cross-contract callbacks/re-entry:** Soroban disallows recursive contract re-entry. Still, a token can fail or behave adversarially and fee/rebasing tokens remain unsupported. State updates occur before token interactions; outgoing transfer assertions ensure recipient credit.
- **Revoked token with existing escrow:** new funding is blocked immediately when the registry is revoked, but outstanding disbursements and fixed-destination refunds are not frozen by registry policy. Ledger expiry still blocks settlement.
- **Off-by-one expiry:** a deadline ledger is inclusive. No allocation can be created with `u32::MAX` expiry, which would make a later reclaim ledger impossible. Expiry is published only when a transaction persists the transition.
- **Deployment and upgrade:** adding token decimal metadata is not automatically backwards-compatible with previously allowlisted on-chain entries. Reapproval or a reviewed migration and a new external audit are necessary before Mainnet release. See `docs/security/issues-20-24-token-refund-expiry.md` for the exact tests and limitations.
