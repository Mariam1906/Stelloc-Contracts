#!/usr/bin/env python3
"""Strict schema checks for PUBLIC Testnet deployment and five incident drills.

Tests and schemas establish completeness and consistency, not that transactions
really happened. An independent operator still checks every explorer reference.
"""
import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
import re
import sys

SOURCE=re.compile(r"[0-9a-f]{40}\Z")
HASH=re.compile(r"[0-9a-f]{64}\Z")
ADDRESS=re.compile(r"[CG][A-Z2-7]{55}\Z")
NETWORK="Test SDF Network ; September 2015"
DRILLS={"emergency-pause","compromised-signer","bad-configuration","reconciliation-mismatch","expiry-refund"}

def need(obj,key):
    if not isinstance(obj,dict) or key not in obj or obj[key] is None or obj[key]=="":
        raise ValueError(f"missing {key}")
    return obj[key]
def digest(obj,key,pattern=HASH):
    val=need(obj,key)
    if not isinstance(val,str) or not pattern.fullmatch(val):raise ValueError(f"invalid {key}")
    return val
def url(obj,key):
    val=need(obj,key)
    if not isinstance(val,str) or not re.fullmatch(r"https://[^\s/]+/[^\s]+",val) or "example." in val:
        raise ValueError(f"not a public evidence URL: {key}")
    return val
def timestamp(obj,key):
    v=need(obj,key)
    if not isinstance(v,str) or not v.endswith("Z"):raise ValueError(f"UTC Z timestamp required: {key}")
    try:ts=datetime.fromisoformat(v.replace("Z","+00:00"))
    except ValueError as e:raise ValueError(f"malformed timestamp: {key}") from e
    if ts.utcoffset().total_seconds()!=0:raise ValueError(f"not UTC: {key}")
    return ts
def common(record):
    if need(record,"network")!="testnet" or need(record,"network_passphrase")!=NETWORK:
        raise ValueError("Testnet network/passphrase mismatch")
    digest(record,"source_commit",SOURCE)
    digest(record,"wasm_sha256")
    contract=need(record,"contract_id")
    if not isinstance(contract,str) or not ADDRESS.fullmatch(contract) or not contract.startswith("C"):
        raise ValueError("invalid contract ID")
    timestamp(record,"recorded_utc")
    url(record,"public_evidence_url")
    signer=need(record,"operator")
    observer=need(record,"independent_observer")
    if not isinstance(signer,str) or not isinstance(observer,str) or signer==observer:
        raise ValueError("missing independent operator/observer")
def deployment(record):
    common(record)
    if record.get("kind")!="deployment":raise ValueError("expected Testnet deployment record")
    digest(record,"deployed_wasm_sha256")
    if record["deployed_wasm_sha256"]!=record["wasm_sha256"]:raise ValueError("on-chain Wasm hash mismatch")
    for key in ("upload_tx","deploy_tx","initialize_tx","smoke_tx"):
        digest(record,key)
    pub=need(record,"deployer_public_key")
    if not isinstance(pub,str) or not ADDRESS.fullmatch(pub) or not pub.startswith("G"):
        raise ValueError("invalid public deployer key")
    if type(record.get("deployment_ledger")) is not int or record["deployment_ledger"]<=0:
        raise ValueError("deployment ledger must be positive")
    for key in ("governance_initialized","token_policy_verified","allocation_readback_matches","allocation_event_verified"):
        if record.get(key) is not True:raise ValueError(f"unverified deployment smoke test: {key}")
    return "PASS complete deployment record; independent RPC verification is still required"
def incidents(record):
    common(record)
    if record.get("kind")!="incident-drills":raise ValueError("expected incident drill record")
    rows=need(record,"drills")
    if not isinstance(rows,list) or len(rows)!=len(DRILLS) or {r.get("scenario") for r in rows}!=DRILLS:
        raise ValueError("all five unique Testnet drill scenarios required")
    metrics={}
    for row in rows:
        scenario=row["scenario"]
        start=timestamp(row,"start_utc")
        detected=timestamp(row,"detected_utc")
        contained=timestamp(row,"contained_utc")
        recovered=timestamp(row,"recovered_utc")
        if not start<=detected<=contained<=recovered:raise ValueError(f"{scenario}: invalid timestamps")
        digest(row,"initiating_tx");digest(row,"recovery_tx")
        url(row,"evidence_url")
        need(row,"residual_risk")
        if row.get("result")!="PASS":raise ValueError(f"{scenario}: drill not successful")
        if row.get("funds_conserved") is not True:raise ValueError(f"{scenario}: funds safety not demonstrated")
        if row.get("authorization_verified") is not True:raise ValueError(f"{scenario}: signer checks missing")
        if type(row.get("mttd_seconds")) is not int or row["mttd_seconds"]!=int((detected-start).total_seconds()):
            raise ValueError(f"{scenario}: MTTD does not match timestamp evidence")
        if type(row.get("mttr_seconds")) is not int or row["mttr_seconds"]!=int((recovered-detected).total_seconds()):
            raise ValueError(f"{scenario}: MTTR does not match timestamp evidence")
        metrics[scenario]={"mttd_seconds":row["mttd_seconds"],"mttr_seconds":row["mttr_seconds"]}
    return metrics

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--file",required=True)
    p.add_argument("--kind",required=True,choices=["deployment","incident-drills"])
    p.add_argument("--source",help="Expected full source commit")
    p.add_argument("--wasm-sha256",help="Expected candidate Wasm SHA-256")
    args=p.parse_args()
    record=json.loads(Path(args.file).read_text(encoding="utf-8"))
    if args.source and record.get("source_commit")!=args.source:raise ValueError("wrong source commit")
    if args.wasm_sha256 and record.get("wasm_sha256")!=args.wasm_sha256:raise ValueError("wrong Wasm")
    result=deployment(record) if args.kind=="deployment" else incidents(record)
    print("PASS structure and cross-evidence consistency:",result)
    print("This is NOT confirmation of actual Testnet execution; independent explorer verification remains mandatory.")

if __name__=="__main__":
    try:main()
    except (ValueError,OSError,KeyError,TypeError,AttributeError) as exc:
        print("TESTNET EVIDENCE FAILED:",exc,file=sys.stderr)
        sys.exit(1)
