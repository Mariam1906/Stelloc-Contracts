# Mainnet deployment checklist

This checklist prepares a release; it does not authorize Mainnet deployment.
The release owner makes a separate cost and risk decision after every gate is
green. The repository never stores deployer secrets.

## Accountable owners

| Responsibility | Named owner | Required evidence |
| --- | --- | --- |
| Release decision and final go/no-go | `@EcstaceeLOR` | Signed release record and approved PR |
| Build, artifact digest and CI | `@EcstaceeLOR` plus GitHub Actions | Passing `Contract release assurance` run |
| Deployer custody and transaction signing | `@EcstaceeLOR` | Public deployer address and custody attestation only |
| Contract verification and application cutover | `@EcstaceeLOR` | Independent verification record and configuration change |
| Incident response and rollback | `@EcstaceeLOR` | Incident record and restored prior contract ID |

One person may coordinate the rehearsal, but a Mainnet go decision requires a
second human reviewer who did not build or sign the deployment. Their GitHub
handle and approval must be added to the release-specific deployment record
before funds or application traffic are enabled. Missing peer approval is an
automatic **NO-GO**.

**New-candidate blocker:** The allocation governance/lifecycle implementation is not covered by the historical manifest or historical review scope. [Issue #11's independent reviewer gate](security/independent-audit-gate.md) remains a separate mandatory **NO-GO** until a fresh signed, digest-bound attestation exists and clients are upgraded for its changed ABI.

The Mainnet verification script now additionally requires an OpenPGP-signed external audit attestation with an exact reviewed source/Wasm digest match and zero unresolved critical/high findings. The release manager independently verifies the reviewer's key fingerprint and conflict declaration. See [independent audit gate](security/independent-audit-gate.md).

## Gate 1: freeze and reproduce the release

- [ ] An independent Soroban reviewer has signed the report for the exact
      source commit and Wasm SHA-256 in `release/manifest.json`; issue #4 is
      closed with no unresolved critical or high finding.
- [ ] Release commit is tagged and protected; all required CI checks pass.
- [ ] `powershell -NoProfile -ExecutionPolicy Bypass -File
      scripts/verify-release.ps1 -Network mainnet -RequireClean` reports `PASS`
      from two independent clean checkouts.
- [ ] Both reviewers record the same Wasm SHA-256 as `release/manifest.json`.
- [ ] Dependency and adversarial-test changes since the Testnet rehearsal are
      reviewed. If contract source or dependencies changed, perform a new
      Testnet rehearsal; previous evidence is invalid.
- [ ] `stellar network ls --long` shows the canonical Mainnet passphrase
      `Public Global Stellar Network ; September 2015` for the `mainnet` alias.
- [ ] Estimated upload, deploy, initialization and operating costs are
      recorded and approved.

**Abort:** missing independent security approval or any version, commit,
digest, passphrase, CI, review or cost mismatch.

## Gate 2: custody and signing

- [ ] A dedicated, minimally funded Mainnet deployer is created outside the
      repository in a hardware-backed or otherwise access-controlled signer.
- [ ] The CLI refers to it only by a local identity alias such as
      `<MAINNET_DEPLOYER_ALIAS>`; no secret is supplied in scripts, command
      arguments, environment variables, issue comments or CI.
- [ ] Deployer and admin public addresses are confirmed out of band by the
      release owner and peer reviewer.
- [ ] Recovery access, signer availability and transaction fee ceiling are
      tested before funding the deployer.

**Abort:** signer identity uncertainty, exposed key material, unexpected
balance, missing peer reviewer or a fee above the approved ceiling.

## Gate 3: upload, deploy and initialize

Run from the verified clean checkout and preserve the complete public output:

```powershell
stellar contract deploy `
  --wasm target/wasm32v1-none/release/stelloc_contracts.wasm `
  --source-account <MAINNET_DEPLOYER_ALIAS> `
  --network mainnet `
  --alias stelloc-vault-mainnet
```

Before initialization, both reviewers verify the successful transactions,
contract ID and fetched Wasm hash. Then initialize once with the separately
confirmed admin public address:

```powershell
stellar contract invoke `
  --id <MAINNET_CONTRACT_ID> `
  --source-account <MAINNET_DEPLOYER_ALIAS> `
  --network mainnet `
  -- initialize --admin <MAINNET_ADMIN_G_ADDRESS>
```

**Abort after upload:** do not create a contract from an unverified Wasm hash.
**Abort after deploy:** do not initialize an unverified contract ID. An
uninitialized deployment can remain unused; create a new reviewed deployment
instead of attempting an improvised repair.

## Gate 4: post-deploy verification

- [ ] Record contract ID; release commit; Wasm upload, deployment and
      initialization transaction hashes; ledgers; UTC timestamps; public
      deployer/admin addresses; CLI/Rust versions; and artifact SHA-256.
- [ ] Fetch the live Wasm with `stellar contract fetch --network mainnet` and
      independently reproduce its SHA-256.
- [ ] A simulated `get-allocation --id 1` returns expected contract error `#4`
      before the first allocation.
- [ ] The first real allocation is zero-balance or minimally funded, satisfies
      the approved policy, can be read back exactly, and emits a matching
      `AllocationCreated` event queried by contract ID.
- [ ] Backend and frontend configuration changes reference the independently
      verified contract ID and remain staged until the release owner says GO.
- [ ] Monitoring covers failed simulations, contract errors, unexpected
      events and balance changes.

**Abort before cutover:** keep the previous contract ID configured and move no
funds. If cutover already occurred, restore the previous configuration, stop
new allocation creation and open an incident. Never copy balances or approvals
without a separately reviewed migration procedure.

## Release record template

Create `docs/deployments/mainnet-YYYY-MM-DD.md` in the deployment PR with all
public evidence, the release owner's GO/NO-GO decision, and the peer reviewer's
named approval. Never record private keys, seed phrases, passwords, recovery
material, signing payloads that are not meant to be public, or RPC credentials.

## New contract feature candidate: NO-GO without renewed independent review

The changes proposed in issues #15–#19 alter the on-chain ABI, accounting invariants, role-rotation interactions, timelocks and emergency pause. The older frozen manifest and independent review scope do not attest to the combined code. Re-run complete Soroban tests, integration rehearsal, source/Wasm freeze, independent review and all signed audit gates before any production deployment. See [combined security design](security/budget-quorum-timelock-pause.md).

## Machine-verifiable Mainnet release assurance (#39)

For any proposed production release, `release/mainnet-evidence.json` must be a distinct signed-and-reviewed document (not the deliberately invalid `release/mainnet-evidence.template.json`) and pass `python3 scripts/mainnet-gate.py --file release/mainnet-evidence.json`. `scripts/verify-release.ps1 -Network mainnet` now also enforces this gate, and the existing detached independent OpenPGP security-audit signature. Production requires authenticated human verification of legal, treasury, governance, independent build, application contracts and incident/drill evidence; the JSON validator only checks completeness and cross-digest consistency. **No Mainnet approval has been issued by this PR.** See [Mainnet attestation gate](release/mainnet-attestation.md).
