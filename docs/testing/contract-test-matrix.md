# Contract public-method and assurance test matrix (#28–#29)

Toolchain is locked by `rust-toolchain.toml` (Rust 1.100.1), `Cargo.lock`, and `soroban-sdk=30.0.0`. The original 49 unit tests are retained. The additional tests are `evidence_commitments_are_nonempty_immutable_and_audited`, `rejected_payments_release_reservations_and_cannot_be_revived`, `unapproved_signers_cannot_reject_or_release_reserved_funds`, and `generated_action_sequences_preserve_budget_and_token_invariants`.

| Public method(s) | Test focus |
| --- | --- |
| `initialize`, `configure_governance`, `get_governance`, `rotate_governance` | initialization, independent signers, quorum, duplicate/invalid rules, rotation |
| `rotate_allocation_roles` | independent replacement identities; prior requests revoked; refund destination unchanged |
| `pause_allocation`, `resume_allocation`, `get_allocation_state`, `sync_allocation_state`, `close_allocation` | transition-matrix exhaustiveness, expiry, zero-balance closure |
| `vault_paused`, `emergency_pause`, `emergency_unpause` | independent quorum, blocked new obligations, refunds remain accessible |
| `schedule_token_change`, `cancel_token_change`, `set_token_allowed`, `is_token_allowed`, `get_token_decimals` | governance delay, revocation, token interface, nonstandard token failures |
| `schedule_recipient_change`, `apply_recipient_change`, `cancel_recipient_change` | two-role authorization, no outstanding reservations, delay, invalid recipients |
| `schedule_approval_policy`, `apply_approval_policy`, `cancel_approval_policy`, `get_approval_policy_for` | threshold, high-value timelock, pending policy versions |
| `create_allocation`, `get_allocation`, `get_allocation_accounting` | duplicates, invalid limits, expiry, budget conservation |
| `deposit` | token authorization, exact transfer, overflow, unexpected token behavior |
| `request_payment`, `get_payment`, `get_payment_approvals` | limits, funded balance, invalid recipients, empty evidence, immutable commitment |
| `approve_payment`, `approve_payment_by` | owner cannot self-approve, approver quorum, duplicate approval, period boundary |
| `execute_payment`, `reject_payment`, `cancel_payment`, `reclaim_expired` | no double payout, cancel releases reservation, exact irreversible refund |
| `get_audit_checkpoint` | per-allocation ordering, digests advance for successful actions but not rejected requests |

## Deterministic stateful fuzzing

The property test walks 12 fixed PRNG seeds through 40 actions each: valid/invalid requests, approvals, repeated settlements, owner cancellations, independent approver rejections, pauses, resumes, expiry and refunds. After **every step**, it asserts:

1. `funded = spent + refunded + balance`.
2. `0 <= approved <= reserved <= balance`.
3. Vault token balance equals the allocation's remaining balance.
4. Recipient token balance equals total recorded spending (no silent double spend).
5. Refund account token balance equals total recorded refunds.

Failed operations must not alter these invariants. On failure the assertion includes `seed` and `step` for exact reproduction. This randomized matrix complements — it does not replace — the explicit authorization, policy and adversarial-token tests above.

CI runs `cargo test --locked` via `scripts/verify-candidate.ps1`, also repeats the deterministic fuzz test with `cargo test --locked --lib generated_action_sequences_preserve_budget_and_token_invariants -- --nocapture`, and validates audit decoder fixtures. Scheduled CI runs nightly. **Live Testnet flows and an independent security audit remain separate evidence gates.**
