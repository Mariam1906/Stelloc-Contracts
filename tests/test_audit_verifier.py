import copy
import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from verify_audit import verify


class AuditVerifierTests(unittest.TestCase):
    def setUp(self):
        self.fixture = json.loads((ROOT / "fixtures/audit-v1.json").read_text())

    def test_synthetic_chain_is_valid(self):
        self.assertEqual(verify(self.fixture)[7][0], 5)

    def test_tampered_amount_detected(self):
        document = copy.deepcopy(self.fixture)
        document["events"][3]["amount"] = 43
        with self.assertRaisesRegex(ValueError, "hash mismatch"):
            verify(document)

    def test_deleted_or_reordered_event_detected(self):
        document = copy.deepcopy(self.fixture)
        del document["events"][1]
        with self.assertRaisesRegex(ValueError, "gap"):
            verify(document)

    def test_forged_previous_digest_detected(self):
        document = copy.deepcopy(self.fixture)
        document["events"][2]["previous_digest"] = "ff" * 32
        with self.assertRaisesRegex(ValueError, "broken previous"):
            verify(document)

    def test_wrong_checkpoint_detected(self):
        document = copy.deepcopy(self.fixture)
        document["checkpoints"][0]["sequence"] += 1
        with self.assertRaisesRegex(ValueError, "checkpoint mismatch"):
            verify(document)

    def test_unknown_fields_detected(self):
        document = copy.deepcopy(self.fixture)
        document["events"][0]["private_document"] = "must never appear"
        with self.assertRaisesRegex(ValueError, "unsupported/missing"):
            verify(document)

    def test_unknown_version_detected(self):
        document = copy.deepcopy(self.fixture)
        document["events"][0]["schema_version"] = 2
        with self.assertRaisesRegex(ValueError, "unknown schema version"):
            verify(document)


if __name__ == "__main__":
    unittest.main()
