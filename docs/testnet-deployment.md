# Testnet deployment and release playbook

This is the exact rehearsal path for a Stelloc vault release. It targets
Stellar Testnet only. Mainnet releases use the additional gates in
[`mainnet-deployment.md`](mainnet-deployment.md).

## Pinned release inputs

The authoritative versions and artifact digest are in
[`release/manifest.json`](../release/manifest.json):

- Rust `1.100.1`, installed by `rust-toolchain.toml`.
- Stellar CLI `30.0.1`; CI verifies the downloaded Linux archive against its
  published SHA-256 before installation.
- Soroban SDK `30.0.0`, resolved by `Cargo.lock`.
- Canonical Testnet passphrase: `Test SDF Network ; September 2015`.

Run the complete preflight from a clean checkout:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File `
  scripts/verify-release.ps1 -Network testnet -RequireClean
```

The command fails closed on a dirty tracked tree, wrong tool version, wrong
network passphrase, test or formatting failure, suspected committed private
key, build failure, or Wasm digest mismatch. Do not deploy after any failure.

## Deployer custody

Create a fresh Testnet-only identity in the operating-system secure store.
Never pass a secret seed directly on the command line, put it in an environment
variable, or record it in GitHub, a terminal transcript, or this repository.

```powershell
stellar keys generate stelloc-testnet-deployer --secure-store
stellar keys public-key stelloc-testnet-deployer
```

Fund only the public key through the official Testnet Friendbot. Confirm the
public key and `testnet` network alias before every signing command.

## Deploy and initialize

Save the public outputs from the deployment: Wasm upload transaction, deploy
transaction, contract ID, initialization transaction and UTC timestamps.

```powershell
stellar contract deploy `
  --wasm target/wasm32v1-none/release/stelloc_contracts.wasm `
  --source-account stelloc-testnet-deployer `
  --network testnet `
  --alias stelloc-vault-testnet

stellar contract invoke `
  --id <TESTNET_CONTRACT_ID> `
  --source-account stelloc-testnet-deployer `
  --network testnet `
  -- initialize --admin <TESTNET_ADMIN_G_ADDRESS>
```

`initialize` is one-time and must be called before allocation creation. Abort
before it if the returned contract ID is not the one shown in the successful
deployment transaction.

## Verify the live contract

Fetch the deployed Wasm into the ignored `target` directory and compare it to
the reviewed digest. The first read-only query must return contract error `#4`
(`AllocationNotFound`) before an allocation exists.

```powershell
stellar contract fetch `
  --id <TESTNET_CONTRACT_ID> `
  --network testnet `
  --out-file target/live-testnet.wasm

Get-FileHash target/live-testnet.wasm -Algorithm SHA256

stellar contract invoke `
  --id <TESTNET_CONTRACT_ID> `
  --source-account stelloc-testnet-deployer `
  --network testnet `
  --send no -- get-allocation --id 1
```

For the rehearsal only, create a zero-balance allocation using Testnet
addresses and query its `AllocationCreated` event. This proves state writes,
authorization, read queries and event indexing without moving tokens.

```powershell
stellar events `
  --network testnet `
  --start-ledger <DEPLOYMENT_LEDGER> `
  --id <TESTNET_CONTRACT_ID> `
  --output json
```

Record the immutable public evidence in
[`deployments/testnet.md`](deployments/testnet.md).

## Abort and rollback decision points

1. **Before upload:** abort on any preflight failure or missing reviewer.
2. **After upload, before deploy:** abort if the upload transaction failed or
   the observed Wasm digest differs from the release manifest.
3. **After deploy, before initialize:** abort if the contract ID or deployment
   transaction cannot be independently verified.
4. **After initialize, before application cutover:** abort if the fetched Wasm,
   read-only query, zero-balance allocation, or event query fails.
5. **After cutover:** restore the previous approved contract ID in application
   configuration. Do not migrate balances or approvals automatically.

Stelloc contracts are stateful and this release has **no in-place upgrade path**. The newer governance candidate does expose a two-or-more-signer quorum-protected emergency pause and unpause, but this does not provide recovery authority over existing balances or the fixed refund destination. A replacement requires a new reviewed deployment and an explicit opt-in balance/state migration plan.
