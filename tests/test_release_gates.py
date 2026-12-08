#!/usr/bin/env python3
"""Checks release assurance fixtures and fails if malformed/tampered records pass."""
import copy
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"scripts"))
import mainnet_gate
import provenance
import security_gate

ROOT=Path(__file__).resolve().parents[1]

def valid_record():
    h="a"*64;commit="b"*40
    return {"schema_version":1,"network":"mainnet","decision":"GO","source_commit":commit,"wasm_sha256":h,"evidence":{
      "audit":{"report_url":"https://review.testnet-audits.org/audit/final","reviewer":"auditor-a","reviewer_signature_fingerprint":"c"*40,"unresolved_critical":0,"unresolved_high":0},
      "governance":{"approval_record_url":"https://records.testnet-audits.org/approval/1","independent_reviewer":"reviewer-b","governance_policy_url":"https://records.testnet-audits.org/policy/1"},
      "reproducible_wasm":{"source_commit":commit,"wasm_sha256":h,"independent_rebuild_sha256":h,"sbom_sha256":h,"provenance_attestation_url":"https://records.testnet-audits.org/attestation/1"},
      "testnet_drills":{"deployment_record_url":"https://records.testnet-audits.org/testnet/1","incident_drill_record_url":"https://records.testnet-audits.org/drill/1","drill_source_commit":commit,"drill_wasm_sha256":h},
      "legal":{"signer":"legal-officer","signed_decision_url":"https://records.testnet-audits.org/legal/1"},
      "treasury":{"signer":"treasury-officer","signed_decision_url":"https://records.testnet-audits.org/treasury/1","approved_max_fee_stroops":500000},
      "cost":{"reviewer":"cost-reviewer","approval_url":"https://records.testnet-audits.org/cost/1","simulated_max_fee_stroops":100000},
      "rollback":{"owner":"incident-officer","playbook_url":"https://records.testnet-audits.org/rollback/1","verified_drill_url":"https://records.testnet-audits.org/rollback/drill"},
      "applications":{"backend_expected_wasm_sha256":h,"frontend_expected_wasm_sha256":h,"backend_config_review_url":"https://records.testnet-audits.org/backend/1","frontend_config_review_url":"https://records.testnet-audits.org/frontend/1"}
    }}

class ReleaseGates(unittest.TestCase):
    def test_schema_only_valid_fixture(self):
        # This is a *synthetic* fixture testing schema logic, not actual approval!
        self.assertIn("PASS",mainnet_gate.check(valid_record()))

    def test_each_missing_evidence_category_blocks(self):
        for category in mainnet_gate.REQUIRED:
            with self.subTest(category=category):
                x=valid_record();del x["evidence"][category]
                with self.assertRaises(ValueError):mainnet_gate.check(x)

    def test_tampered_source_hash_fee_and_independence_block(self):
        tests=[
          lambda r:r["evidence"]["reproducible_wasm"].update(independent_rebuild_sha256="f"*64),
          lambda r:r["evidence"]["applications"].update(backend_expected_wasm_sha256="f"*64),
          lambda r:r["evidence"]["testnet_drills"].update(drill_wasm_sha256="f"*64),
          lambda r:r["evidence"]["treasury"].update(approved_max_fee_stroops=2),
          lambda r:r["evidence"]["audit"].update(unresolved_high=1),
          lambda r:r["evidence"]["legal"].update(signer="reviewer-b"),
        ]
        for change in tests:
            x=valid_record();change(x)
            with self.assertRaises(ValueError):mainnet_gate.check(x)

    def test_unsigned_default_must_remain_no_go(self):
        x=json.loads((ROOT/"release/mainnet-evidence.template.json").read_text())
        with self.assertRaises(ValueError):mainnet_gate.check(x)

    def test_expired_security_exception_is_rejected(self):
        import datetime as dt
        with self.assertRaises(ValueError):
            security_gate.check_exceptions(ROOT/"security/advisory-exceptions.json",dt.date(2027,2,1))

    def test_provenance_detects_wasm_tampering(self):
        with tempfile.TemporaryDirectory() as td:
            path=Path(td)/"fake.wasm"
            path.write_bytes(b"\x00asm\x01\x00\x00\x00")
            x=provenance.manifest(path,"b"*40)
            self.assertEqual(x["wasm_sha256"],hashlib.sha256(path.read_bytes()).hexdigest())
            path.write_bytes(path.read_bytes()+b"tampered")
            with self.assertRaises(ValueError):
                provenance.verify(x,path)

if __name__=="__main__":unittest.main()
