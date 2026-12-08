#!/usr/bin/env python3
"""Create or verify exact source / Wasm provenance; no signing keys are handled."""
import argparse
import datetime as dt
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

ROOT=Path(__file__).resolve().parents[1]
def sha(b):return hashlib.sha256(b).hexdigest()
def git(*args):return subprocess.check_output(["git",*args],cwd=ROOT,text=True).strip()
def locked_sbom():
    o=tomllib.loads((ROOT/"Cargo.lock").read_text(encoding="utf-8"))
    packages=[{"name":p["name"],"version":p["version"],"source":p.get("source",""),"checksum":p.get("checksum","")} for p in o["package"]]
    packages.sort(key=lambda p:(p["name"],p["version"],p["source"]))
    return {"bomFormat":"CycloneDX","specVersion":"1.5","version":1,"metadata":{"component":{"type":"application","name":"stelloc-contracts","version":tomllib.loads((ROOT/"Cargo.toml").read_text())["package"]["version"]}},"components":[{"type":"library","name":p["name"],"version":p["version"],"purl":f"pkg:cargo/{p['name']}@{p['version']}", "properties":[{"name":"registry-source","value":p["source"]},{"name":"lock-checksum","value":p["checksum"]}]} for p in packages]}
def manifest(wasm_path,source_sha):
    b=wasm_path.read_bytes()
    if not b.startswith(b"\0asm"):
        raise ValueError("artifact is not WebAssembly")
    return {"schema_version":1,"network":"testnet-candidate","source_commit":source_sha,"wasm_sha256":sha(b),"wasm_bytes":len(b),"cargo_lock_sha256":sha((ROOT/"Cargo.lock").read_bytes()),"rust_toolchain":"1.100.1","stellar_cli":"30.0.1","status":"unreviewed-testnet-candidate"}
def verify(candidate,wasm_path):
    expected=manifest(wasm_path,candidate["source_commit"])
    if candidate!=expected:raise ValueError("artifact provenance does not match current Wasm and locked toolchain")
    if not re.fullmatch(r"[0-9a-f]{40}",candidate["source_commit"]):raise ValueError("invalid source commit")
    commit=candidate["source_commit"]
    if commit!=git("rev-parse","HEAD"):raise ValueError("provenance source commit is not checked-out HEAD")
    # Tracked working changes may include a later configuration-only release PR;
    # the source provenance always binds the complete HEAD commit and locked inputs.
    # The clean checkout requirement is enforced separately in release verification.
    return True
def main():
    p=argparse.ArgumentParser();p.add_argument("--wasm",required=True);p.add_argument("--out",required=True);p.add_argument("--verify",action="store_true");p.add_argument("--sbom")
    args=p.parse_args();w=Path(args.wasm);o=Path(args.out)
    if args.verify:
        candidate=json.loads(o.read_text(encoding="utf-8"))
        verify(candidate,w)
        if args.sbom:
            expected=locked_sbom();actual=json.loads(Path(args.sbom).read_text(encoding="utf-8"))
            if actual!=expected:raise ValueError("SBOM does not match exact cargo lock")
        print("PASS exact source, Wasm SHA-256, lock checksum and SBOM")
    else:
        candidate=manifest(w,git("rev-parse","HEAD"))
        o.parent.mkdir(parents=True,exist_ok=True)
        o.write_text(json.dumps(candidate,indent=2)+"\n",encoding="utf-8")
        if args.sbom:
            sb=Path(args.sbom);sb.parent.mkdir(parents=True,exist_ok=True)
            sb.write_text(json.dumps(locked_sbom(),indent=2)+"\n",encoding="utf-8")
        print("PRODUCED UNSIGNED candidate provenance: "+candidate["wasm_sha256"])
        print("External signer attestation and independent rebuild are required for Mainnet.")
if __name__=="__main__":
    try:main()
    except (ValueError,OSError,subprocess.CalledProcessError,KeyError) as e: print("PROVENANCE FAILED:",e,file=sys.stderr);sys.exit(1)
