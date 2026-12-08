#!/usr/bin/env python3
"""Reproducible native-host resource regression gate and Wasm-size check.

Host fees are indicative historical tariff estimates, NOT live Testnet fees.
An external Testnet simulation is required to record actual resource fees.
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
    pattern = r"BENCH\\|([a-z-]+)\\|(\\d+)\\|(\\d+)\\|(\\d+)\\|(\\d+)\\|(\\d+)\\|(\\d+)\\|(\\d+)\\|(\\d+)"
    keys = (
        "cpu", "memory", "memory_read_entries", "write_entries",
        "disk_read_bytes", "write_bytes", "contract_events_size_bytes",
        "estimated_fee_stroops",
    )
    for row in re.findall(pattern, text):
        name, *values = row
        if name in seen:
            raise ValueError(f"duplicate resource sample: {name}")
        seen[name] = dict(zip(keys, map(int, values)))
    missing = EXPECTED - seen.keys()
    if missing or seen.keys() - EXPECTED:
        raise ValueError(f"missing/unexpected resource samples: {sorted(missing)} / {sorted(seen.keys()-EXPECTED)}")
    for name, entry in seen.items():
        for metric in keys:
            limit = limits["operations"][name][metric]
            value = entry[metric]
            if not ((1 if metric in ("cpu", "memory") else 0) <= value <= limit):
                raise ValueError(f"{name} {metric} {value} outside allowed 1..{limit}")
        print(f"RESOURCE {name}: CPU={entry['cpu']}; memory={entry['memory']}; writes={entry['write_entries']}; estimated_fee_stroops={entry['estimated_fee_stroops']}")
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
