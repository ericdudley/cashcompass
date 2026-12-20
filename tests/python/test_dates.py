from datetime import date
import unittest

from src.platform.dates import date_context_label, fmt_date, fmt_date_with_context


class TestDateContextLabels(unittest.TestCase):
    def setUp(self):
        self.today = date(2026, 12, 20)  # Sunday

    def test_relative_labels_omit_weekday(self):
        self.assertEqual(date_context_label("2026-12-20", today=self.today), "Today")
        self.assertEqual(date_context_label("2026-12-19", today=self.today), "Yesterday")
        self.assertEqual(date_context_label("2026-12-21", today=self.today), "Tomorrow")

    def test_other_dates_use_short_weekday(self):
        self.assertEqual(date_context_label("2026-12-18", today=self.today), "Fri")
        self.assertEqual(date_context_label("2026_12_22", today=self.today), "Tue")

    def test_invalid_date_returns_empty_context(self):
        self.assertEqual(date_context_label("invalid", today=self.today), "")
        self.assertEqual(fmt_date_with_context("invalid", today=self.today), "invalid")

    def test_fmt_date_with_context_preserves_display_date(self):
        self.assertEqual(fmt_date("2026_12_18"), "Dec 18, 2026")
        self.assertEqual(
            fmt_date_with_context("2026_12_20", today=self.today),
            "Today · Dec 20, 2026",
        )
        self.assertEqual(
            fmt_date_with_context("2026_12_19", today=self.today),
            "Yesterday · Dec 19, 2026",
        )
        self.assertEqual(
            fmt_date_with_context("2026_12_21", today=self.today),
            "Tomorrow · Dec 21, 2026",
        )
        self.assertEqual(
            fmt_date_with_context("2026_12_18", today=self.today),
            "Fri · Dec 18, 2026",
        )


if __name__ == "__main__":
    unittest.main()
