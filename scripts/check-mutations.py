#!/usr/bin/env python3
"""Fail closed unless selected financial-control mutations are killed by Rust tests.

Each case builds in an isolated temporary checkout with a shared Cargo target
cache. Production source is never modified. A compiler error does not count
as a killed mutation: the selected test must execute and report FAILED.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]

# Every mutation changes a real guard into a no-op, not merely its error label.
MUTATIONS = (
    (
        "owner-approver-separation",
        "if policy.owner == policy.approver {",
        "if false && policy.owner == policy.approver {",
        "requires_an_independent_approver",
    ),
    (
        "per-payment-cap",
        "if amount > allocation.per_payment_limit {",
        "if false && amount > allocation.per_payment_limit {",
        "rejects_payment_requests_above_the_allocation_limit",
    ),
    (
        "recipient-allowlist",
        "if !allocation.allowed_recipients.contains(recipient) {",
        "if false && !allocation.allowed_recipients.contains(recipient) {",
        "rejects_payment_requests_to_recipients_outside_the_policy",
    ),
    (
        "unreserved-budget",
        "if amount > spendable {",
        "if false && amount > spendable {",
        "rejects_payment_requests_that_exceed_the_funded_balance",
    ),
)


def evaluate(name: str, original: str, mutant: str, test_name: str, source: str, target: str) -> None:
    count = source.count(original)
    if count != 1:
        raise RuntimeError(f"{name}: expected one matching guard, found {count}")
    with tempfile.TemporaryDirectory(prefix=f"stelloc-mutant-{name}-") as temp:
        root = Path(temp)
        (root / "src").mkdir()
        for file in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml"):
            shutil.copy2(ROOT / file, root / file)
        (root / "src" / "lib.rs").write_text(source.replace(original, mutant, 1))
        environment = dict(os.environ, CARGO_TARGET_DIR=target)
        result = subprocess.run(
            ["cargo", "test", "--locked", "--lib", test_name, "--", "--nocapture"],
            cwd=root, env=environment, text=True,
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
            timeout=900,
            check=False,
        )
        log = result.stdout
        # Guard weakening must compile and be detected by a *failing test*;
        # compilation failures, missing tests and success all fail the gate.
        killed = (
            result.returncode != 0
            and "test result: FAILED" in log
            and f"test::{' '.join(test_name.split())}" in log
            and "test result: FAILED. 0 passed" in log
        )
        print(f"MUTATION {name}: {'KILLED' if killed else 'SURVIVED OR INVALID'}")
        if not killed:
            print(log[-6000:])
            raise RuntimeError(f"{name}: guard weakening was not detected by an executing test")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--list", action="store_true", help="List mutation coverage")
    parser.add_argument("--case", choices=[x[0] for x in MUTATIONS])
    args = parser.parse_args()
    cases = [m for m in MUTATIONS if args.case is None or m[0] == args.case]
    for name, _, _, test_name in cases:
        print(f"{name} -> {test_name}")
    if args.list:
        return 0
    source = (ROOT / "src" / "lib.rs").read_text()
    target = str((ROOT / "target").absolute())
    for name, original, mutant, test_name in cases:
        evaluate(name, original, mutant, test_name, source, target)
    print(f"PASS: {len(cases)} security mutations killed by independent regression tests")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (RuntimeError, subprocess.TimeoutExpired) as error:
        print(f"MUTATION GATE FAILED: {error}", file=sys.stderr)
        raise SystemExit(1)
