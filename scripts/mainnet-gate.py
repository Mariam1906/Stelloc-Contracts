#!/usr/bin/env python3
"""Offline fail-closed evidence gate; it never signs, deploys or approves Mainnet."""
import argparse
import datetime as dt
import json
from pathlib import Path
import re
import sys

REQUIRED={
    "audit":{"fields":["report_url","reviewer","reviewer_signature_fingerprint","unresolved_critical","unresolved_high"],"zero":["unresolved_critical","unresolved_high"]},
    "governance":{"fields":["approval_record_url","independent_reviewer","governance_policy_url"]},
    "reproducible_wasm":{"fields":["source_commit","wasm_sha256","independent_rebuild_sha256","sbom_sha256","provenance_attestation_url"],"match":["wasm_sha256","independent_rebuild_sha256"]},
    "testnet_drills":{"fields":["deployment_record_url","incident_drill_record_url","drill_source_commit","drill_wasm_sha256"]},
    "legal":{"fields":["signer","signed_decision_url"]},
    "treasury":{"fields":["signer","signed_decision_url","approved_max_fee_stroops"]},
    "cost":{"fields":["reviewer","approval_url","simulated_max_fee_stroops"]},
    "rollback":{"fields":["owner","playbook_url","verified_drill_url"]},
    "applications":{"fields":["backend_expected_wasm_sha256","frontend_expected_wasm_sha256","backend_config_review_url","frontend_config_review_url"]},
}
HASH=re.compile(r"[0-9a-f]{64}\Z")
FULL_COMMIT=re.compile(r"[0-9a-f]{40}\Z")
def safe_url(value):
    return isinstance(value,str) and re.fullmatch(r"https://[^\s/]+/[^\s]+",value) is not None and "example." not in value
def check(record):
    if record.get("schema_version")!=1:raise ValueError("unknown release gate schema")
    if record.get("network")!="mainnet":raise ValueError("release network must be mainnet")
    if record.get("decision")!="GO":raise ValueError("decision must be explicitly GO")
    if not isinstance(record.get("release_owner"),str) or not record["release_owner"].strip():raise ValueError("missing accountable release owner")
    evidence=record.get("evidence")
    if not isinstance(evidence,dict):raise ValueError("missing release evidence")
    for section,spec in REQUIRED.items():
        value=evidence.get(section)
        if not isinstance(value,dict):raise ValueError(f"NO-GO: missing {section} evidence")
        for f in spec["fields"]:
            if f not in value or value[f] is None or value[f] is False or value[f] == "":raise ValueError(f"NO-GO: {section}.{f} missing")
            if f.endswith("_url") and not safe_url(value[f]):raise ValueError(f"NO-GO: {section}.{f} must be real HTTPS evidence")
        for f in spec.get("zero",[]):
            if type(value[f]) is not int or value[f]!=0:raise ValueError(f"NO-GO: {section}.{f} unresolved")
        for f in spec.get("match",[]):
            if value[f]!=value[spec["match"][0]]:raise ValueError("NO-GO: independent Wasm mismatch")
    art=evidence["reproducible_wasm"]
    for k in ("wasm_sha256","independent_rebuild_sha256","sbom_sha256"):
        if not isinstance(art[k],str) or not HASH.fullmatch(art[k]):raise ValueError(f"NO-GO: {k} malformed")
    if not isinstance(art["source_commit"],str) or not FULL_COMMIT.fullmatch(art["source_commit"]):raise ValueError("NO-GO: source commit malformed")
    for k in ("drill_source_commit",):
        if evidence["testnet_drills"][k]!=art["source_commit"]:raise ValueError("NO-GO: old Testnet drill source")
    if evidence["testnet_drills"]["drill_wasm_sha256"]!=art["wasm_sha256"]:raise ValueError("NO-GO: old Testnet drill Wasm")
    for k in ("backend_expected_wasm_sha256","frontend_expected_wasm_sha256"):
        if evidence["applications"][k]!=art["wasm_sha256"]:raise ValueError(f"NO-GO: application hash mismatch: {k}")
    for k in ("approved_max_fee_stroops",):
        if type(evidence["treasury"][k]) is not int or evidence["treasury"][k]<=0:raise ValueError("NO-GO: invalid treasury cap")
    if type(evidence["cost"]["simulated_max_fee_stroops"]) is not int or not 0<evidence["cost"]["simulated_max_fee_stroops"]<=evidence["treasury"]["approved_max_fee_stroops"]:
        raise ValueError("NO-GO: simulated fee exceeds treasury-approved limit")
    if evidence["governance"]["independent_reviewer"] == evidence["legal"]["signer"]:
        raise ValueError("NO-GO: peer approval must not be self-attested")
    if evidence["governance"]["independent_reviewer"] == evidence["treasury"]["signer"]:
        raise ValueError("NO-GO: peer and treasury sign-off must be independent")
    for k in ("source_commit","wasm_sha256"):
        if record.get(k)!=art[k]:raise ValueError(f"NO-GO: top-level {k} mismatch")
    return "PASS evidence schema and cross-hash consistency; external signatures and actual reviewer identities require separate validation"
def main():
    p=argparse.ArgumentParser();p.add_argument("--file",required=True);args=p.parse_args()
    record=json.loads(Path(args.file).read_text(encoding="utf-8"))
    print(check(record))
if __name__=="__main__":
    try:main()
    except (ValueError,KeyError,TypeError,OSError) as e:print("NO-GO:",e,file=sys.stderr);sys.exit(1)
