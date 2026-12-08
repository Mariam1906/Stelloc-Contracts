# Reproducible Soroban resource measurements (#34)

The Rust regression test
`resource_metered_allocation_payment_and_worst_case_policy` emits **six
structured BENCH records** for allocation creation, funding, a payment
request, approval, execution and a 50-recipient policy. Each record measures
test-host Soroban CPU instruction and memory costs, estimated ledger reads/writes/byte footprint, emitted event bytes and a model-based fee in stroops for the isolated action,
resetting the meter before each invocation. The CI script
`scripts/check-benchmarks.py` checks those against
`benchmarks/ceilings.json`, and separately checks the compiled production Wasm
byte count. Missing records or a regression beyond a ceiling fail CI.

Commands from a clean checkout with Rust 1.100.1 and Stellar CLI 30.0.1:

```sh
cargo test --locked --lib resource_metered_allocation_payment_and_worst_case_policy -- --nocapture | tee /tmp/stelloc-bench.log
stellar contract build --locked
python3 scripts/check-benchmarks.py --log /tmp/stelloc-bench.log --wasm target/wasm32v1-none/release/stelloc_contracts.wasm
```

The test-host meter **underestimates Wasm execution costs**. Host-side ledger-entry and fee estimates are reproducible but approximate; the fee model uses historical Mainnet configuration and is **not a current Testnet fee quote**. It omits actual transaction-size and other network simulation overhead. The network's live price schedule, real ledger-entry TTL rent and final charged fees require a separate RPC simulation. CI
must never report these values as if they were collected on Testnet.

To produce complete network evidence before considering issue #34
fully closed, deploy the exact candidate Wasm in an isolated, minimally-funded
Testnet environment and use `stellar contract invoke --cost` with real
test accounts. Record exact invocations for normal and maximum-recipient
allocation creation, funding, request, approval, settlement, expiry refund,
failure cases, and a repeated request. Capture:

- Contract ID, Wasm SHA-256, source commit, ledger height and date;
- simulation `cpu_instructions`, memory bytes, ledger read/write entry counts
  and bytes, transaction size, TTL rent and `min_resource_fee` (stroops);
- nominal network base fee, quoted transaction fee and actual transaction fee;
- success/error outcomes and resource deltas against approved baselines.

Soroban host model fees and live network fee quotes are *distinct dimensions*.
Run Testnet simulations again when protocol/ledger prices change, and fail
release on missing or substantially regressed real results. Network fees are
variable; no numbers are fabricated here. Mainnet stays NO-GO pending
independent audit and approval.
