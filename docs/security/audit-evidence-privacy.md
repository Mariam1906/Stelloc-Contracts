# Allocation audit and evidence privacy review (#26–#27)

## Evidence format and trust boundary

`request_payment` continues accepting a **32-byte digest only**, and rejects the all-zero value. It never accepts a URL, ciphertext, human name, email, file body or unbounded arbitrary text as a reference. The recorded digest and amount are immutable through the existing payment lifecycle; the contract exposes no evidence-edit endpoint. `reject_payment` requires a current, authorized approver and permanently releases the payment reservation with a typed rejection event.

Create the digest off-chain, e.g. `SHA256("STELLOC/EVIDENCE/V1" || 0x00 || canonical_private_document)`, using a controlled canonical encoding. Preserve the private evidence in a separately access-controlled system; never submit it directly to a public transaction or event. If an attacker intentionally passes 32 bytes of sensitive plaintext, the contract **cannot cryptographically prove** that the input was properly hashed. Client-side validation and review are still necessary. Avoid short low-entropy evidence, which can be recovered by dictionary guessing; a private random nonce or high-entropy commitment may be necessary.

## Audit integrity

The contract emits `AuditRecorded` with allocation and payment identifiers, an event kind, a monotonic per-allocation sequence, a previous digest, a canonical hash and (for payment actions) the evidence digest. Hash-chain heads are committed to Soroban persistent state as `AuditCheckpoint` and queryable. A regular event with transaction metadata supplies additional ledger anchoring; on-chain contract state supplies the authoritative latest head. Rewriting, dropping or reordering an indexed record becomes detectable when the verifier replays all records from genesis and compares with the on-chain head. **Events are not a replacement for finality checks or validated RPC evidence.**

The audit digest binds event IDs, action type, amount, ledger, sequence, previous commitment and evidence reference. Allocation policy and payment recipient details are visible in the corresponding legacy typed event; indexers must link the matching event within the successful transaction, not infer recipient ownership from the digest alone.

## Privacy impact and residual risks

- **On-chain**: allocation/payment IDs, token/account addresses in legacy events, raw-token amounts, ledger metadata and opaque 32-byte commitments. Publicly visible, potentially linkable, immutable on confirmed ledgers.
- **Never on-chain**: personal documents, attachment bytes, customer names, plaintext invoice numbers, URLs with credentials or identifying query parameters, encryption keys, salts needed to decode evidence.
- **Off-chain**: controlled-access originals, per-tenant authorization, retention/deletion, per-request access audit, incident response and user notices. Do not log raw evidence in CI or RPC tests.
- **Residual risk**: public wallet and transaction patterns may reidentify users; hashed low-entropy records can be guessed; a malicious client may intentionally commit a plaintext 32-byte value. Legal/privacy owners must approve data minimization and jurisdiction-specific notices before production.

This document is a contributor privacy-impact review, **not independent legal approval or an external security audit**.
