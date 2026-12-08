#!/usr/bin/env python3
"""Require role-separated OpenPGP detached approvals for Mainnet GO.

Never creates signatures or imports/trusts arbitrary keys from the evidence.
The release operator must establish trusted public keys out of band.
"""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys

ROLES=("governance","legal","treasury","cost","rollback","release")
HEX40OR64=re.compile(r"(?:[A-F0-9]{40}|[A-F0-9]{64})\Z")
SOURCE=re.compile(r"[0-9a-f]{40}\Z")
WASM=re.compile(r"[0-9a-f]{64}\Z")

def signer(record, role):
    evidence=record["evidence"]
    return {
       "governance":evidence["governance"]["independent_reviewer"],
       "legal":evidence["legal"]["signer"],
       "treasury":evidence["treasury"]["signer"],
       "cost":evidence["cost"]["reviewer"],
       "rollback":evidence["rollback"]["owner"],
       "release":record["release_owner"],
    }[role]

def check_approval(data,role,source,wasm,expected_name,expected_fingerprint):
    if data.get("role")!=role or data.get("network")!="mainnet" or data.get("decision")!="GO":
        raise ValueError(f"{role}: not an explicit Mainnet GO")
    if data.get("source_commit")!=source or data.get("wasm_sha256")!=wasm:
        raise ValueError(f"{role}: wrong reviewed artifact")
    if data.get("signer")!=expected_name:
        raise ValueError(f"{role}: signer does not match release record")
    fingerprint=data.get("signer_fingerprint")
    if fingerprint!=expected_fingerprint:
        raise ValueError(f"{role}: signer not in trusted fingerprint registry")
    if not HEX40OR64.fullmatch(fingerprint):
        raise ValueError(f"{role}: malformed public fingerprint")
    stamp=data.get("approved_utc")
    if not isinstance(stamp,str) or not re.fullmatch(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z",stamp):
        raise ValueError(f"{role}: invalid UTC approval timestamp")

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--record",required=True)
    p.add_argument("--trusted",required=True)
    p.add_argument("--directory",required=True)
    args=p.parse_args()
    record=json.loads(Path(args.record).read_text(encoding="utf-8"))
    source=record.get("source_commit","")
    wasm=record.get("wasm_sha256","")
    if not isinstance(source,str) or not SOURCE.fullmatch(source):raise ValueError("source SHA missing")
    if not isinstance(wasm,str) or not WASM.fullmatch(wasm):raise ValueError("Wasm digest missing")
    trusted=json.loads(Path(args.trusted).read_text(encoding="utf-8"))
    if set(trusted.get("fingerprints",{}))!=set(ROLES):raise ValueError("trusted signer registry incomplete")
    if record.get("release_owner")==record.get("evidence",{}).get("governance",{}).get("independent_reviewer"):
        raise ValueError("release manager and independent governance reviewer must differ")
    for role in ROLES:
        expected=trusted["fingerprints"][role]
        if not isinstance(expected,str) or not HEX40OR64.fullmatch(expected):
            raise ValueError(f"{role}: trusted fingerprint is missing")
        path=Path(args.directory)/f"{role}.json"
        signature=Path(str(path)+".asc")
        if not path.is_file() or not signature.is_file():raise ValueError(f"{role}: missing detached signed approval")
        data=json.loads(path.read_text(encoding="utf-8"))
        check_approval(data,role,source,wasm,signer(record,role),expected)
        proc=subprocess.run(["gpg","--status-fd","1","--verify",str(signature),str(path)],capture_output=True,text=True,check=False)
        if proc.returncode:
            raise ValueError(f"{role}: signature invalid")
        signatures=re.findall(r"^\[GNUPG:\] VALIDSIG ([A-F0-9]{40,64})(?:\s|$)",proc.stdout,re.M)
        if expected not in signatures:raise ValueError(f"{role}: verified signature from wrong fingerprint")
        print(f"PASS role={role}; fingerprint and reviewed artifact bound; signer signature verified")
    print("PASS six cryptographic role approvals. Independent real-world signer identities still require human verification.")

if __name__=="__main__":
    try:main()
    except (ValueError,KeyError,TypeError,OSError) as e:
        print("MAINNET APPROVALS NO-GO:",e,file=sys.stderr)
        sys.exit(1)
