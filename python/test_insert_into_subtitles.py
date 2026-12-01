import json
import tempfile
import unittest
from pathlib import Path

import insert_into_subtitles


class InsertIntoSubtitlesTests(unittest.TestCase):
    def write_subtitles(self, directory, data):
        path = Path(directory) / "subtitles.json"
        path.write_text(json.dumps(data), encoding="utf-8")
        return path

    def test_inserts_entry_adjusts_times_and_shifts_later_indexes(self):
        original = [
            {"Index": 0, "Start Time": "00:00:01,000", "End Time": "00:00:05,000", "Text": "first"},
            {"Index": 1, "Start Time": "00:00:05,000", "End Time": "00:00:09,000", "Text": "second"},
        ]
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_subtitles(directory, original)

            insert_into_subtitles.insert_into_subtitles(path, 1, "Host", 2)

            result = json.loads(path.read_text(encoding="utf-8"))
        self.assertEqual([entry["Index"] for entry in result], [0, 1, 2])
        self.assertEqual(result[0]["End Time"], "00:00:03,000")
        self.assertEqual(result[1], {
            "Index": 1,
            "Start Time": "00:00:03,000",
            "End Time": "00:00:05,000",
            "Speaker": "Host",
            "Text": "",
        })
        self.assertEqual(result[2]["Start Time"], "00:00:05,000")

    def test_missing_predecessor_does_not_change_file(self):
        original = [{"Index": 0, "Start Time": "00:00:01,000", "End Time": "00:00:05,000"}]
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_subtitles(directory, original)
            before = path.read_text(encoding="utf-8")

            with self.assertRaisesRegex(ValueError, "Index 4"):
                insert_into_subtitles.insert_into_subtitles(path, 5)

            self.assertEqual(path.read_text(encoding="utf-8"), before)

    def test_malformed_time_does_not_change_file(self):
        original = [{"Index": 0, "Start Time": "not a time", "End Time": "00:00:05,000"}]
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_subtitles(directory, original)
            before = path.read_text(encoding="utf-8")

            with self.assertRaises(ValueError):
                insert_into_subtitles.insert_into_subtitles(path, 1)

            self.assertEqual(path.read_text(encoding="utf-8"), before)

    def test_malformed_json_is_reported_without_rewriting_file(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "subtitles.json"
            path.write_text("{", encoding="utf-8")

            with self.assertRaises(json.JSONDecodeError):
                insert_into_subtitles.insert_into_subtitles(path, 1)

            self.assertEqual(path.read_text(encoding="utf-8"), "{")


if __name__ == "__main__":
    unittest.main()
