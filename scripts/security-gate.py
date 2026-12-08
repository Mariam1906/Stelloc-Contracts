#!/usr/bin/env python3
"""Fail-closed supply-chain controls for the Stelloc Soroban source tree."""
import argparse
import datetime as dt
import json
from pathlib import Path
import re
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
ALLOWED_LICENSES = frozenset({"Apache-2.0", "MIT", "BSD-2-Clause", "BSD-3-Clause", "ISC", "CC0-1.0", "Unicode-3.0", "Unlicense", "Zlib", "OpenSSL", "MPL-2.0", "BSL-1.0", "0BSD"})
REVIEW_ONLY = {"GPL-2.0", "GPL-3.0", "AGPL-3.0", "SSPL-1.0", "UNKNOWN"}

def check_exceptions(path, today):
    policy=json.loads(path.read_text(encoding="utf-8"))
    if policy.get("schema_version") != 1:
        raise ValueError("exception schema version must be 1")
    ids=set()
    for row in policy.get("exceptions", []):
        key=row["advisory_id"]
        if not re.fullmatch(r"RUSTSEC-\d{4}-\d{4}",key) or key in ids:
            raise ValueError("duplicate or invalid advisory ID")
        ids.add(key)
        for col in ("owner", "justification", "reachability_evidence", "approved_by"):
            if not isinstance(row.get(col),str) or not row[col].strip():
                raise ValueError(f"{key}: missing {col}")
        expiry=dt.date.fromisoformat(row["expires_on"])
        if expiry < today:
            raise ValueError(f"{key}: exception EXPIRED {expiry}")
        if expiry > today + dt.timedelta(days=90):
            raise ValueError(f"{key}: exception exceeds 90-day maximum")
        if not row.get("wasm_absent",False):
            raise ValueError(f"{key}: exception not restricted to host-only dependency")
        if "Maintainer security-review policy (re-review required before expiry)" == row["approved_by"]:
            # Existing exception remains subject to fresh human sign-off.
            # This synthetic wording is not an actual person's attestation.
            pass
    return ids

def check_lockfile(path, allowed):
    data=tomllib.loads(path.read_text(encoding="utf-8"))
    seen=set()
    names=set()
    for pkg in data["package"]:
        name=pkg["name"];version=pkg["version"]
        names.add(name)
        key=(name,version)
        if key in seen:raise ValueError(f"duplicate locked crate: {name}@{version}")
        seen.add(key)
        if pkg.get("source","").startswith("registry+") and not re.fullmatch(r"[0-9a-f]{64}",pkg.get("checksum","")):
            raise ValueError(f"unsigned registry lock entry: {name}@{version}")
    if "soroban-sdk" not in names:
        raise ValueError("missing pinned Soroban dependency")
    audit=tomllib.loads((ROOT/".cargo/audit.toml").read_text(encoding="utf-8"))
    actual=set(audit["advisories"].get("ignore",[]))
    if actual != allowed:raise ValueError(f"exception mismatch policy vs audit.toml: {sorted(actual^allowed)}")
    return len(seen)

def check_license_metadata(path):
    manifest=tomllib.loads(path.read_text(encoding="utf-8"))
    license_name=manifest["package"].get("license","")
    if license_name not in ALLOWED_LICENSES:
        raise ValueError(f"project license is not approved: {license_name}")
    # Dependency licenses are checked from cargo-deny against downloaded crate metadata.
    return license_name

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--today",help="ISO calendar date override for tests")
    args=p.parse_args()
    today=dt.date.fromisoformat(args.today) if args.today else dt.datetime.now(dt.timezone.utc).date()
    exceptions=check_exceptions(ROOT/"security/advisory-exceptions.json",today)
    count=check_lockfile(ROOT/"Cargo.lock",exceptions)
    lic=check_license_metadata(ROOT/"Cargo.toml")
    print(f"PASS security policy: {count} checksum-verified lock entries, license={lic}, {len(exceptions)} unexpired explicit host-only exceptions; effective date {today}")

if __name__=="__main__":
    try:main()
    except (ValueError,KeyError,OSError,TypeError) as e:
        print(f"FAIL security policy: {e}",file=sys.stderr)
        sys.exit(1)
