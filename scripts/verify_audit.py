#!/usr/bin/env python3
"""Verify on-chain Stelloc AuditRecorded v1 event fields from a JSON export.

The export must contain confirmed and ordered AuditRecorded event fields only.
Never include private evidence bodies in the JSON.
"""
from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

DOMAIN = b"STELLOC/AUDIT/V1"
ZERO = "00" * 32
FIELDS = {
    "allocation_id", "event_kind", "schema_version", "payment_id", "sequence",
    "ledger", "amount", "evidence_digest", "previous_digest", "digest",
}


def digest_hex(event: dict) -> str:
    if set(event) != FIELDS:
        raise ValueError("unsupported/missing audit fields")
    if event["schema_version"] != 1 or event["event_kind"] not in range(1, 22):
        raise ValueError("unknown schema version or audit event kind")
    try:
        integer_fields = (
            (event["schema_version"], 4, False),
            (event["allocation_id"], 8, False),
            (event["payment_id"], 8, False),
            (event["event_kind"], 4, False),
            (event["sequence"], 8, False),
            (event["ledger"], 4, False),
            (event["amount"], 16, True),
        )
        encoded = b"".join(
            value.to_bytes(width, "big", signed=signed)
            for value, width, signed in integer_fields
        )
        fields = (event["evidence_digest"], event["previous_digest"], event["digest"])
        if any(not isinstance(value, str) or len(value) != 64 for value in fields):
            raise ValueError("invalid digest length")
        raw = [bytes.fromhex(value) for value in fields]
    except (AttributeError, OverflowError, TypeError, ValueError) as exc:
        raise ValueError("malformed canonical audit input") from exc
    return hashlib.sha256(DOMAIN + encoded + raw[0] + raw[1]).hexdigest()


def verify(document: dict) -> dict[int, tuple[int, str]]:
    if document.get("schema") != "stelloc.audit.v1":
        raise ValueError("unknown audit document schema")
    heads: dict[int, tuple[int, str]] = {}
    for index, event in enumerate(document["events"]):
        expected_sequence, expected_previous = heads.get(event["allocation_id"], (0, ZERO))
        if event["sequence"] != expected_sequence + 1:
            raise ValueError(f"event {index}: gap or duplicate audit sequence")
        if event["previous_digest"] != expected_previous:
            raise ValueError(f"event {index}: broken previous-digest link")
        if digest_hex(event) != event["digest"]:
            raise ValueError(f"event {index}: hash mismatch")
        heads[event["allocation_id"]] = (event["sequence"], event["digest"])
    expected = {
        row["allocation_id"]: (row["sequence"], row["digest"])
        for row in document["checkpoints"]
    }
    if expected != heads:
        raise ValueError("checkpoint mismatch or missing allocation")
    return heads


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: verify_audit.py EVENT_EXPORT.json", file=sys.stderr)
        return 2
    try:
        document = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
        heads = verify(document)
    except (ValueError, KeyError, TypeError) as exc:
        print(f"verification failed: {exc}", file=sys.stderr)
        return 1
    print(f"verified {len(document['events'])} audit records in {len(heads)} chain(s)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
