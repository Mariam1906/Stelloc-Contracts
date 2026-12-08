# Contract safety closure: refunds, token registry, transfers, integer precision and ledger expiry (Issues #20–#24)

This is an **implementation and testing specification**, not an independent security audit or proof of a Mainnet-ready deployment. Only the exact source revision and the completed CI runs can establish test status.

## Issue #20 — safe expiry, refunds, and recovery

- A newly configured allocation permanently commits to an exact `refund_address`. The destination cannot be the vault contract itself; this prevents self-refunds being treated as completed recovery. The wallet must be verified independently before deposits because it cannot be changed by governance after creation.
- `expires_at_ledger == u32::MAX` is invalid: there would be no representable later ledger on which `reclaim_expired` could run.
- At any ledger **strictly greater than** the expiry, any caller may reclaim the **entire unspent balance** to the original refund destination, without approver, owner, or quorum authorization, even while globally paused. Existing reserved/approved ledger accounting is reconciled; pending requests cannot be executed after expiry.
- A missing approver or obsolete recipient cannot block refund. Before expiry, available signers can use already-existing timelocked approval/recipient rotation where applicable, subject to authorization and outstanding reservation rules; this does not bypass existing security constraints.
- A **lost/inaccessible refund wallet is not recoverable** under these policies. There is deliberately no administrative destination override. The current design does not offer a separate pre-expiry emergency withdrawal; treasury owners must plan for that limitation.

## Issue #21 — governed token registry and compatibility

- Existing governance quorum, time-lock, cancellation, and events remain mandatory for enable/disable operations. `TokenPolicyChanged`, `TokenChangeScheduled`, and `TokenChangeCancelled` are the auditable policy history.
- Enabling a token probes the SEP-41-compatible `decimals()` and `balance(address)` methods using fallible calls; a missing/incompatible interface is rejected. The supported precision is **0 through 18 decimals**, recorded under `TokenDecimals(address)` and published as `TokenInterfaceValidated`.
- Allocation creation and subsequent deposits require a currently allowlisted token and metadata consistency. A token whose reported decimals change is rejected from new funding. Disabling the token removes metadata and blocks subsequent **deposits**, including for existing allocations. Existing funded obligations can still settle, and immutable-destination refunds remain available after expiry.
- **Important upgrade compatibility:** previously allowlisted entries from an earlier Wasm may not have stored decimal metadata. An approved, timelocked re-enablement (or a separately audited migration) is necessary before new allocations or deposits on those legacy entries. This is a new candidate ABI/storage contract, not an in-place production migration.

## Issue #22 — external token calls and unsafe behavior

- Deposits use checked allocation and accounting updates and then require the vault's on-chain token balance to increase by **exactly** the raw deposited amount.
- Payments and refunds require both the vault debit and the recipient/refund credit to be **exactly** the raw amount. Missing transfers and fee-on-transfer/short-credit behavior cause `UnexpectedTokenBalance`.
- **Mismatch is a host trap** via `panic_with_error!` rather than a recoverable `Result::Err` after an external call. This ensures the contract and token subinvocations are rolled back together, even if the token transfer reported success.
- The other external-call failure mode is a token contract trap during `transfer`, which propagates and aborts the invocation. The Soroban host prohibits recursive re-entry into the same contract execution stack; state effects are also positioned before interactions.
- Adversarial tests use a token exposing valid balance/decimals methods while deliberately doing nothing or delivering one unit less, and assert that accounting remains unchanged on failure.
- A malicious token can **lie consistently** in its `balance` response, freeze assets, or otherwise violate expected asset behavior. Runtime checks are not a substitute for governance due diligence, vetted token code/issuers, or a professional audit. Tokens with transfer fees, rebasing or nonstandard balance semantics are not supported.

## Issue #23 — arithmetic and decimal boundaries

- **All ledger amounts are i128 raw smallest units**. The vault never converts decimal strings or rounds; user interfaces and backend transaction constructors must convert decimal display amounts to integers exactly and reject extra fractional digits.
- Minimum positive deposit/payment is 1 raw unit; zero and negative amounts are invalid. `checked_add`, `checked_sub`, and accounting invariants constrain all funds, reservations, approvals, spends and refunds.
- Tests include 0, 6, 7 and 18 decimal tokens, a 2-unit limit versus 3-unit request, zero amounts, overflow at `i128::MAX`, and high-value/low-value approval delays. A request can never be rounded down by contract logic to bypass a limit.

## Issue #24 — exact-ledger expiry behavior

- `expires_at_ledger` is the **last usable ledger**, inclusive; on ledger equal to the expiry, permitted deposits, approvals, and executions may still occur, subject to all other safeguards.
- At `current_ledger > expires_at_ledger`, new deposits/requests/approvals/executions fail. Permissionless reclaim is then available.
- Soroban has no autonomous clock-based contract invocation: `get_allocation_state` can derive expiry without persisting it. Only `sync_allocation_state` or `reclaim_expired` materializes the transition on-chain. The transition emits both `AllocationStateChanged` and `AllocationExpiryObserved` with `expires_at_ledger` and the observation ledger; external indexers should not mistake a read-only derived status for an emitted event.
- Tests check last valid ledger, first expired ledger, prohibited spending, first successful refund, state transition and event counts.

## Verification and rollout

Run from the repository root using its pinned toolchain:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --locked
cargo build --release --target wasm32v1-none --locked
```

The repository's `scripts/verify-candidate.ps1` and GitHub Actions release assurance also run a pinned Stellar CLI build and dependency scanning. Do not assert passing checks before GitHub reports successful runs for this commit. Test flows use mock authorization: repeat authorization-tree, ledger-boundary, WASM and known-token tests in Testnet. The new public `get_token_decimals` method, new events, error codes, and metadata keys need coordinated backend/client and review updates. **Do not reuse a previously approved release manifest or audit signature for the modified contract.**
