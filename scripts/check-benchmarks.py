#!/usr/bin/env python3
"""Reproducible native-host resource regression gate and Wasm-size check.

Native Soroban test host metering is NOT a network fee estimator.
An external Testnet simulation must separately record fee and ledger footprint.
"""
import argparse
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
EXPECTED = {
    "create-allocation", "deposit", "request-payment",
    "approve-payment", "execute-payment", "max-recipients-allocation",
}

def main() -> int:
    p = argparse.ArgumentParser()
    p.add_argument("--log", required=True)
    p.add_argument("--wasm", required=True)
    p.add_argument("--ceilings", default=str(ROOT / "benchmarks" / "ceilings.json"))
    args = p.parse_args()
    limits = json.loads(Path(args.ceilings).read_text())
    text = Path(args.log).read_text(errors="replace")
    seen = {}
    for name, cpu, memory in re.findall(r"BENCH\|([a-z-]+)\|(\d+)\|(\d+)", text):
        if name in seen:
            raise ValueError(f"duplicate resource sample: {name}")
        seen[name] = {"cpu": int(cpu), "memory": int(memory)}
    missing = EXPECTED - seen.keys()
    if missing or seen.keys() - EXPECTED:
        raise ValueError(f"missing/unexpected resource samples: {sorted(missing)} / {sorted(seen.keys()-EXPECTED)}")
    for name, entry in seen.items():
        for metric in ("cpu", "memory"):
            limit = limits["operations"][name][metric]
            value = entry[metric]
            if not (0 < value <= limit):
                raise ValueError(f"{name} {metric} {value} outside allowed 1..{limit}")
        print(f"RESOURCE {name}: {entry['cpu']} native CPU; {entry['memory']} native bytes")
    size = Path(args.wasm).stat().st_size
    if not 0 < size <= limits["wasm_bytes"]:
        raise ValueError(f"Wasm size {size} exceeds {limits['wasm_bytes']}")
    print(f"RESOURCE WASM_BYTES {size} <= {limits['wasm_bytes']}")
    print("PASS: reproducible native-host and Wasm resource regression gates")
    print("NOTE: No Testnet RPC fee or ledger footprint was inferred from these native samples.")
    return 0

if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (ValueError, OSError, KeyError) as exc:
        print(f"RESOURCE GATE FAILED: {exc}", file=sys.stderr)
        raise SystemExit(1)
