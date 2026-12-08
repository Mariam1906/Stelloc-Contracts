#!/usr/bin/env python3
"""Fail if the shipping vault exposes an unreviewed Wasm upgrade/migration hook."""
from pathlib import Path
import re
import sys

source = (Path(__file__).resolve().parents[1] / "src" / "lib.rs").read_text()
code = source.split("#[cfg(test)]", 1)[0]
for phrase in (
    "update_current_contract_wasm",
    "update_current_contract_wasm_with_metadata",
    ".deployer()",
    "authorize_as_current_contract",
):
    if phrase in code:
        print(f"IMMUTABILITY FAILED: unexpected upgrade-related capability {phrase}", file=sys.stderr)
        raise SystemExit(1)
methods = re.findall(r"\bpub fn\s+([a-z][a-z0-9_]*)\s*\(", code)
if any("upgrad" in method or "migrat" in method for method in methods):
    print("IMMUTABILITY FAILED: upgrade or migration callable is present", file=sys.stderr)
    raise SystemExit(1)
print("PASS: immutable candidate has no source-level upgrade/migration entry point")
print("NOTE: compiled Wasm inspection and independent deployed-bytecode sign-off remain required")
