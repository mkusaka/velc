import unittest

from rank import evidence


class EvidenceTest(unittest.TestCase):
    def test_annotation_and_function_receipts_stay_distinct(self):
        reading = {"decided by": "reading", "basis": "Kani cannot check initialization across indirect calls"}
        self.assertEqual(evidence(reading, ()), "reading (annotation)")
        self.assertEqual(evidence(reading, ("search/array_elements",)), "test")
        self.assertEqual(evidence({"basis": "native cstr_slice test; Kani cannot check CStr"}, ()), "test")
        self.assertEqual(evidence({"basis": "Kani check_load checks the read from a stack i32, not TLS"}, ()), "Kani")
        self.assertEqual(evidence({"basis": "bounded Kani check_refuse with a local errno slot"}, ()), "Kani with model")
        self.assertEqual(evidence({"basis": "bounded Kani check_odd16 uses a native-tested SSE2 model"}, ()), "Kani with model")
        self.assertEqual(evidence({}, ()), "unlisted in annotations/pbt/fuzz")


if __name__ == "__main__":
    unittest.main()
