import importlib.util
import json
import tempfile
import unittest
from pathlib import Path


MODULE_PATH = Path(__file__).with_name("transcription_status_server.py")
SPEC = importlib.util.spec_from_file_location("transcription_status_server", MODULE_PATH)
status_server = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
SPEC.loader.exec_module(status_server)


def write_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")


class TranscriptionStatusServerTests(unittest.TestCase):
    def setUp(self):
        self.tempdir = tempfile.TemporaryDirectory()
        self.addCleanup(self.tempdir.cleanup)
        self.analysis_root = Path(self.tempdir.name).resolve()

    def write_comparison(self, run_id, comparison, manifest=None, receipts=None):
        run_dir = self.analysis_root / run_id
        write_json(run_dir / "comparison.json", comparison)
        if manifest is not None:
            write_json(run_dir / "manifest.json", manifest)
        for name, receipt in (receipts or {}).items():
            write_json(run_dir / "merge-receipts" / name, receipt)

    def test_comparison_summary_counts_and_fallback_metadata(self):
        run_id = "album-one/track-one/20260102T120000Z"
        comparison = {
            "target": {},
            "generated_at": "2026-01-02T12:00:00Z",
            "source": {"model": "comparison-model"},
            "summary": {"matched": 4},
            "alignments": [
                {"text_action": "review", "speaker_action": "approved"},
                {"text_action": "approved", "speaker_action": "none"},
                {"text_action": "none", "speaker_action": "review"},
            ],
            "speaker_mappings": [{}, {}],
            "metadata": {
                "aliases": ["Alias One", "Alias Two"],
                "establishments": ["Place One"],
            },
        }
        manifest = {
            "created_at": "2026-01-02T11:00:00Z",
            "status": "completed",
            "track": {
                "album": "Album One",
                "album_slug": "album-one",
                "track": "Track One",
                "track_slug": "track-one",
            },
            "request": {"model": "manifest-model"},
        }
        self.write_comparison(
            run_id,
            comparison,
            manifest,
            {"20260102T120001Z.json": {"merged": True}},
        )

        summary = status_server.comparison_summary(
            self.analysis_root / run_id / "comparison.json",
            self.analysis_root,
        )

        self.assertEqual(summary["id"], run_id)
        self.assertEqual(summary["album"], "Album One")
        self.assertEqual(summary["album_slug"], "album-one")
        self.assertEqual(summary["track"], "Track One")
        self.assertEqual(summary["track_slug"], "track-one")
        self.assertEqual(summary["model"], "comparison-model")
        self.assertEqual(summary["analysis_created_at"], "2026-01-02T11:00:00Z")
        self.assertEqual(summary["analysis_status"], "completed")
        self.assertEqual(summary["alignment_count"], 3)
        self.assertEqual(summary["review_lines"], 2)
        self.assertEqual(summary["approved_lines"], 2)
        self.assertEqual(summary["speaker_mappings"], 2)
        self.assertEqual(summary["metadata_proposals"], 3)
        self.assertTrue(summary["merged"])
        self.assertEqual(summary["merge_count"], 1)
        self.assertEqual(summary["summary"], {"matched": 4})

    def test_comparison_summary_falls_back_to_manifest_and_run_id(self):
        run_id = "fallback-album/fallback-track/older-run"
        manifest = {
            "created_at": "2025-12-01T00:00:00Z",
            "track": {
                "album": "Fallback Album",
                "track": "Fallback Track",
            },
            "request": {"model": "fallback-model"},
        }
        self.write_comparison(run_id, {"alignments": [], "metadata": {}, "summary": {}}, manifest)

        summary = status_server.comparison_summary(
            self.analysis_root / run_id / "comparison.json",
            self.analysis_root,
        )

        self.assertEqual(summary["album"], "Fallback Album")
        self.assertEqual(summary["track"], "Fallback Track")
        self.assertEqual(summary["model"], "fallback-model")
        self.assertFalse(summary["merged"])

    def test_merge_index_orders_runs_and_aggregates_statistics(self):
        newer = "album-one/track-one/20260102T120000Z"
        older = "album-two/track-two/20260101T120000Z"
        self.write_comparison(
            newer,
            {
                "generated_at": "2026-01-02T12:00:00Z",
                "target": {"album": "Album One", "album_slug": "album-one", "track": "Track One", "track_slug": "track-one"},
                "alignments": [
                    {"text_action": "review"},
                    {"text_action": "approved"},
                ],
                "speaker_mappings": [],
                "metadata": {"aliases": [], "establishments": []},
            },
            receipts={"one.json": {"merged": True}, "two.json": {"merged": True}},
        )
        self.write_comparison(
            older,
            {
                "generated_at": "2026-01-01T12:00:00Z",
                "target": {"album": "Album Two", "album_slug": "album-two", "track": "Track Two", "track_slug": "track-two"},
                "alignments": [{"speaker_action": "review"}],
                "speaker_mappings": [{}],
                "metadata": {"aliases": ["Alias"], "establishments": []},
            },
        )

        index = status_server.merge_index(self.analysis_root)

        self.assertEqual(
            [run["id"] for run in index["runs"]],
            [newer, older],
        )
        self.assertEqual(index["stats"]["comparison_runs"], 2)
        self.assertEqual(index["stats"]["tracks"], 2)
        self.assertEqual(index["stats"]["review_lines"], 2)
        self.assertEqual(index["stats"]["approved_lines"], 1)
        self.assertEqual(index["stats"]["merge_receipts"], 2)
        self.assertEqual(index["stats"]["merged_runs"], 1)

    def test_merge_detail_success(self):
        run_id = "album-one/track-one/20260102T120000Z"
        comparison = {
            "generated_at": "2026-01-02T12:00:00Z",
            "target": {"album": "Album One", "album_slug": "album-one", "track": "Track One", "track_slug": "track-one"},
            "alignments": [{"text_action": "review"}],
            "speaker_mappings": [{"diarized_speaker": "SPEAKER_00"}],
            "metadata": {"aliases": ["Alias One"]},
        }
        self.write_comparison(
            run_id,
            comparison,
            manifest={"status": "completed"},
            receipts={
                "20260102T120001Z.json": {"kind": "merge", "applied": True},
            },
        )

        detail = status_server.merge_detail(self.analysis_root, run_id)

        self.assertIsNotNone(detail)
        self.assertEqual(detail["run"]["id"], run_id)
        self.assertEqual(detail["alignments"], comparison["alignments"])
        self.assertEqual(detail["speaker_mappings"], comparison["speaker_mappings"])
        self.assertEqual(detail["metadata"], comparison["metadata"])
        self.assertEqual(detail["receipts"], [{"kind": "merge", "applied": True}])

    def test_merge_detail_rejects_missing_comparison_and_traversal(self):
        self.assertIsNone(status_server.merge_detail(self.analysis_root, "missing/run/id"))
        self.assertIsNone(status_server.merge_detail(self.analysis_root, "../outside"))
        self.assertIsNone(status_server.merge_detail(self.analysis_root, str(self.analysis_root.parent)))

    def test_missing_and_malformed_json_return_safe_fallbacks(self):
        missing_status = self.analysis_root / "missing-status.json"
        malformed_status = self.analysis_root / "malformed-status.json"
        missing_status_value = self.analysis_root / "missing-value.json"
        malformed_status.write_text("{not-json", encoding="utf-8")
        missing_status_value.write_text("[]", encoding="utf-8")

        self.assertIsNone(status_server.load_status(missing_status))
        self.assertIsNone(status_server.load_status(malformed_status))
        self.assertEqual(status_server.load_json(missing_status), {})
        self.assertEqual(status_server.load_json(malformed_status), {})
        self.assertEqual(status_server.load_json(missing_status_value), {})


if __name__ == "__main__":
    unittest.main()
