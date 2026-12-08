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
import validate_testnet_evidence as testnet
import verify_approvals

ROOT=Path(__file__).resolve().parents[1]

def valid_record():
    h="a"*64;commit="b"*40
    return {"schema_version":1,"network":"mainnet","decision":"GO","release_owner":"independent-release-manager","source_commit":commit,"wasm_sha256":h,"evidence":{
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

    def test_role_approval_checks_are_exact_source_and_signer_bound(self):
        rec=valid_record();fp="A"*40
        approve={
            "role":"legal","network":"mainnet","decision":"GO",
            "source_commit":rec["source_commit"],
            "wasm_sha256":rec["wasm_sha256"],
            "signer":"legal-officer","signer_fingerprint":fp,
            "approved_utc":"2026-12-08T21:01:02Z",
        }
        verify_approvals.check_approval(approve,"legal",rec["source_commit"],rec["wasm_sha256"],"legal-officer",fp)
        approve["signer"]="fake-legal"
        with self.assertRaises(ValueError):
            verify_approvals.check_approval(approve,"legal",rec["source_commit"],rec["wasm_sha256"],"legal-officer",fp)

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


def fake_testnet_record(kind="deployment"):
    values={
      "kind":kind,"network":"testnet","network_passphrase":testnet.NETWORK,
      "source_commit":"b"*40,"wasm_sha256":"a"*64,
      "contract_id":"C"+"A"*55,"recorded_utc":"2026-12-08T20:00:00Z",
      "public_evidence_url":"https://testnet-audits.org/records/synthetic",
      "operator":"test-operator-A","independent_observer":"test-operator-B",
    }
    if kind=="deployment":
        values.update({
          "deployed_wasm_sha256":"a"*64,"upload_tx":"c"*64,
          "deploy_tx":"d"*64,"initialize_tx":"e"*64,"smoke_tx":"f"*64,
          "deployer_public_key":"G"+"B"*55,"deployment_ledger":123,
          "governance_initialized":True,"token_policy_verified":True,
          "allocation_readback_matches":True,"allocation_event_verified":True
        })
    else:
        values["drills"]=[{
          "scenario":n,"start_utc":"2026-12-08T20:00:00Z",
          "detected_utc":"2026-12-08T20:01:00Z",
          "contained_utc":"2026-12-08T20:02:00Z",
          "recovered_utc":"2026-12-08T20:03:00Z",
          "initiating_tx":"c"*64,"recovery_tx":"d"*64,
          "evidence_url":"https://testnet-audits.org/records/"+n,
          "residual_risk":"synthetic fixture; not executed",
          "result":"PASS","authorization_verified":True,"funds_conserved":True,
          "mttd_seconds":60,"mttr_seconds":120,
        } for n in sorted(testnet.DRILLS)]
    return values

class TestnetEvidenceChecks(unittest.TestCase):
    def test_structurally_complete_synthetic_deployment(self):
        self.assertIn("PASS",testnet.deployment(fake_testnet_record()))

    def test_deployment_missing_token_admission_or_wasm_mismatch_fails(self):
        x=fake_testnet_record();x["token_policy_verified"]=False
        with self.assertRaises(ValueError):testnet.deployment(x)
        x=fake_testnet_record();x["deployed_wasm_sha256"]="f"*64
        with self.assertRaises(ValueError):testnet.deployment(x)

    def test_structurally_complete_synthetic_incident_drills(self):
        x=fake_testnet_record("incident-drills")
        self.assertEqual(len(testnet.incidents(x)),5)

    def test_incomplete_drill_and_false_recovery_metrics_fail(self):
        x=fake_testnet_record("incident-drills");x["drills"].pop()
        with self.assertRaises(ValueError):testnet.incidents(x)
        x=fake_testnet_record("incident-drills");x["drills"][0]["mttr_seconds"]=1
        with self.assertRaises(ValueError):testnet.incidents(x)

    def test_wrong_network_or_observer_impersonation_fails(self):
        x=fake_testnet_record();x["network_passphrase"]="Public Global Stellar Network ; September 2015"
        with self.assertRaises(ValueError):testnet.deployment(x)
        x=fake_testnet_record();x["independent_observer"]=x["operator"]
        with self.assertRaises(ValueError):testnet.deployment(x)

if __name__=="__main__":unittest.main()
