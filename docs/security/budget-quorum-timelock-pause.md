# Stelloc vault controls for issues #15–#19

**Candidate status:** source changes, unit-test cases and CI checks prepared. Do not treat this document or a passing unit test as an independent security audit or Mainnet authorization.

## Scope and compatibility

This contribution incorporates upstream's threshold-governance, signer/role rotation, and allocation-lifecycle model (#10–#14). The global emergency pause and privileged token changes use the **existing minimum two-signer governance quorum**, not a second independent guardian system. The contract changes the ABI and storage and must not be automatically upgraded in an existing deployment.

**Breaking token administration flow:** `initialize(admin)` and `configure_governance(signers, threshold)` retain the upstream one-time bootstrap and minimum two-signer quorum. Token admission now additionally requires `schedule_token_change(token, allowed, approvals)` followed by the minimum ledger delay before `set_token_allowed(token, allowed, approvals)`. Independent, active governance signers authorize scheduling, cancellation and execution. Rotation of governance signers remains available.

Other new methods include `emergency_pause(approvals)`, `emergency_unpause(approvals)`, `vault_paused`, `get_allocation_accounting`, `schedule_recipient_change`, `apply_recipient_change`, `cancel_recipient_change`, `schedule_approval_policy`, `apply_approval_policy`, `cancel_approval_policy`, `approve_payment_by`, `get_payment_approvals`, `get_approval_policy_for` and `cancel_payment`.

On-chain storage records, serialized event schemas and client-facing contract specs change. Existing deployed contract IDs keep the old behavior; they are not upgraded by this source-only PR.

## #15 — Funded / reserved / approved / spent / refunded accounting

Per-allocation `AllocationAccounting` tracks five nonnegative `i128` counters. Let `balance` be the vault's current unspent allocation balance and `available` the unreserved amount:

```text
funded = spent + refunded + balance
0 <= approved <= reserved <= balance
available = balance - reserved
```

The contract checks these invariants whenever accounting is updated/read. A successful payment request reserves exactly its amount; an approval quorum increments `approved` once; execution atomically decrements `reserved` and `approved`, decrements `balance`, increments `spent` and transfers the exact token amount. Cancellation releases the entire reservation (and approved amount if applicable), marks the payment permanently cancelled, and publishes an event. At ledger expiry, remaining `balance` is atomically refunded to the precommitted destination and all outstanding, now-unexecutable reservations and approval totals are cleared.

New requests use `available`, while execution revalidates the existing reservation and fresh policy without mistakenly requiring funds to be *available twice*. No global counter is inferred from a single token balance because multiple allocations may share the token; off-chain reconciliation should aggregate all allocation records for each token and account for any unsolicited token transfers.

## #16 — Bounded deterministic recipient rules

The allowlist contains between one and 50 distinct `Address` values. Its contents cannot include the allocation owner, the allocation approver, or the vault's own contract address. Duplicate entries are rejected at creation and update. Matching uses exact `Address` membership, never string prefixes or case folding.

Updates replace the entire set, are authorized by the current allocation owner **and** independent approver, and may not be scheduled/applied while any funds are reserved by pending payments. After a ten-ledger review delay, both actors must authorize the update again. Applying an update emits `RecipientsChanged` with the resulting version and complete new set. The same two actors can cancel a scheduled update, which emits `PolicyChangeCancelled` (type 1).

## #17 — Per-allocation approval quorum and prospective policy versioning

The default policy preserves legacy behavior: one designated approver and a threshold of one. An allocation can adopt 1-of-N, 2-of-N, etc. using a bounded `ApprovalPolicy` with 1–10 distinct approvers. The requester/owner is never a valid approver. A duplicate signer is never counted twice and cannot approve a request repeatedly.

Changing the policy requires the independent owner and original designated approver to schedule it, at least ten ledger sequences to pass, and their authorization again at application. New signers explicitly authenticate their acceptance at application. `ApprovalPolicyChanged` records the version, threshold and high-value parameters. Every payment captures its own immutable `PaymentApproval` snapshot (eligible signers, threshold, version, accrued votes and timelock). **Old requests retain old approval terms; policy changes do not retroactively alter authorization or delays.**

The legacy `approve_payment(id)` calls the original designated approver; `approve_payment_by(id, approver)` allows any eligible signer on the request snapshot. `PaymentApproved` occurs only when the full threshold is reached and `PaymentApprovalRecorded` records each distinct vote.

## #18 — Timelocks, review boundaries and cancellation

All global token admission/removal, recipient policy replacement and approval-quorum policy changes require **at least 10 ledger advances** between scheduling and execution. The contract checks `sequence >= execute_at_ledger`; earlier invocations fail with `ChangeTimelocked`. Cancellation is explicit and independently authorized. An unexecuted schedule cannot be silently overwritten; schedule keys must be executed or cancelled first.

An approval policy may additionally define a positive high-value threshold and minimum delay of **five ledgers**. A payment amount at or above that threshold receives a frozen `ready_at_ledger` at request time and cannot execute sooner, even after enough approvals. Cancelling a high-value payment releases its reservation and marks the payment unexecutable.

Stellar ledger sequences, not wall-clock estimates, are authoritative. A stalled chain does not imply a timelock elapsed. In a transaction containing several operations, the execution check still compares the chain's current ledger sequence. Boundary tests cover one ledger before and the exact permitted ledger.

## #19 — Global emergency pause

`emergency_pause(approvals)` and `emergency_unpause(approvals)` both require the current governance quorum of distinct approved signers to authorize. A repeated pause or unpause rejects; every successful transition emits `VaultPauseChanged` with the approving signer set and governance version.

**Blocked while globally paused:** new allocation creation, deposits, payment requests, payment approvals, payment execution, token admission changes and scheduling/applying recipient or approval policies.

**Still permitted while globally paused:** read-only inspection, cancellation of outstanding payments or pending changes, governance unpause, and permissionless `reclaim_expired` to an allocation's original refund address after expiry. This avoids using an emergency switch to lock refunds indefinitely.

## Tests and operational release gate

Relevant unit tests added in `src/lib.rs`:
- `reservation_accounting_prevents_overcommit_and_reconciles_transfers`
- `cancelled_requests_release_reservations_and_cannot_settle`
- `refund_reconciles_spent_reserved_and_unspent_funds_after_expiry`
- `recipient_rules_reject_duplicates_self_payments_and_vault_destination`
- `recipient_update_requires_two_roles_delay_and_no_reservations`
- `quorum_count_is_distinct_and_changes_only_for_future_requests`
- `high_value_release_is_timelocked_at_exact_ledger_boundary`
- `token_timelock_cancellation_and_two_party_emergency_pause`
- `paused_vault_blocks_new_activity_but_expired_refunds_remain_callable`
- `policy_cancellation_and_invalid_thresholds_are_fail_closed`
- `governance_bootstrap_requires_distinct_signers_and_quorum`
- `recipient_update_waits_for_all_requests_created_during_review`

Run `scripts/verify-candidate.ps1` in the GitHub Actions PR workflow: secret scan, `cargo fmt --all -- --check`, locked Clippy with warnings denied, `cargo test --locked`, and locked Stellar Wasm build. This candidate script **does not** assert that its Wasm digest equals the historical `release/manifest.json`. The old frozen verification remains for historical main releases. Reproduce and independently audit the new final binary, update the release manifest from an approved review, and coordinate backend/frontend ABI changes **before** considering Mainnet cutover.

## Explicit residual risks

- The governance quorum counts distinct **addresses**, not necessarily distinct people or organizations. Operators must maintain independent signer custody.
- Governance signers can be rotated only by the prior quorum with new-signer acceptance. Outstanding payment authorization is invalidated by allocation-role rotation, and its reserved amount is released without iterating old payment records. Never store private key material in the repository.
- Multiple pending approvals do not reserve different physical tokens: accounting is per allocation and relies on atomic Soroban token operations.
- A malicious/defective allowlisted token could still violate expectations; independent review and carefully curated token admission remain necessary.
- Time-triggered execution is not automatic: a submitted transaction must invoke a function after the required ledger.
- Changes here do not cure an existing deployed Testnet vault; a new reviewed deployment and integration migration are necessary.

### Interaction with upstream governance and lifecycle

This merge preserves `configure_governance`, `rotate_governance`, `rotate_allocation_roles`, `pause_allocation`, `resume_allocation`, `get_allocation_state`, `sync_allocation_state`, and `close_allocation`. Payment requests now record both a role epoch and a versioned approval snapshot. A governance-authorized role rotation invalidates pending old-epoch payments, releases their reserved/approved aggregate, resets the approval policy to the new approver prospectively, and cancels pending owner/approver rule-change schedules. Local pauses and global pauses are independently enforced. Existing upstream governance/lifecycle tests remain included.
