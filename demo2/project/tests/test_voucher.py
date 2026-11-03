import unittest

from checkout.voucher import is_valid


class TestVoucher(unittest.TestCase):
    def test_valid(self):
        self.assertTrue(is_valid("SUMR-2026"))

    def test_invalid(self):
        for code in ["sumr-2026", "SUM-2026", "SUMR2026", "SUMR-20266", ""]:
            self.assertFalse(is_valid(code), code)
