import copy
import importlib.util
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock


MODULE_PATH = Path(__file__).with_name("lpc_whisper_batch.py")
SPEC = importlib.util.spec_from_file_location("lpc_whisper_batch", MODULE_PATH)
batch = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
SPEC.loader.exec_module(batch)


def make_track(number, slug):
    return {
        "Track_Number": number,
        "Track_Title": f"Track {number}",
        "Track_Slug": slug,
    }


def make_album(tracks):
    return {
        "Album": "Album One",
        "Album_Slug": "album-one",
        "USB_Directory": "Album One",
        "Tracks": tracks,
    }


def make_args(root):
    return batch.parser().parse_args([
        "--album", "album-one",
        "--usb-root", str(root / "usb"),
        "--analysis-root", str(root / "analysis"),
        "--url", "http://localhost:7860",
    ])


class WhisperBatchTests(unittest.TestCase):
    def test_build_status_sorts_tracks_and_initializes_totals(self):
        album = make_album([make_track(2, "second"), make_track(1, "first")])

        with mock.patch.object(batch, "now", return_value="2026-01-02T03:04:05+00:00"):
            status = batch.build_status(album, "test-model", "http://localhost:7860/path")

        self.assertEqual(status["status"], "queued")
        self.assertEqual(status["created_at"], status["updated_at"])
        self.assertEqual(status["album"], {"title": "Album One", "slug": "album-one"})
        self.assertEqual(status["model"], "test-model")
        self.assertEqual([track["slug"] for track in status["tracks"]], ["first", "second"])
        self.assertTrue(all(track["status"] == "pending" for track in status["tracks"]))
        self.assertEqual(
            status["totals"],
            {"all": 2, "pending": 2, "running": 0, "completed": 0, "failed": 0},
        )

    def test_resolve_audio_uses_a_unique_fuzzy_filename_match(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            album_dir = root / "Album One"
            album_dir.mkdir()
            candidate = album_dir / "abcdefghix.mp3"
            candidate.write_bytes(b"audio")
            track = {"USB_Filename": "abcdefghij.mp3"}

            with mock.patch.object(batch.analysis, "resolve_usb_audio", side_effect=FileNotFoundError):
                resolved = batch.resolve_audio(root, make_album([]), track)

            self.assertEqual(resolved, candidate.resolve())

    def test_resolve_audio_rejects_ambiguous_and_missing_fuzzy_matches(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            album_dir = root / "Album One"
            album_dir.mkdir()
            for name in ("abcdefghix.mp3", "abcdefghiy.mp3"):
                (album_dir / name).write_bytes(b"audio")

            with mock.patch.object(batch.analysis, "resolve_usb_audio", side_effect=FileNotFoundError):
                with self.assertRaises(FileNotFoundError):
                    batch.resolve_audio(
                        root, make_album([]), {"USB_Filename": "abcdefghij.mp3"}
                    )

                with self.assertRaises(FileNotFoundError):
                    batch.resolve_audio(
                        root, make_album([]), {"USB_Filename": "unrelated.mp3"}
                    )

    def test_run_records_ordered_track_transitions_and_timestamps(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            album = make_album([make_track(2, "second"), make_track(1, "first")])
            snapshots = []
            original_write_status = batch.write_status
            run_paths = [root / "runs" / "first", root / "runs" / "second"]
            for path in run_paths:
                path.mkdir(parents=True)

            def capture_status(path, status):
                if path.name == "status.json":
                    snapshots.append(copy.deepcopy(status))
                original_write_status(path, status)

            def subprocess_result(command, **_kwargs):
                if command[2] == "analyze":
                    return mock.Mock(returncode=0, stdout=f"{run_paths.pop(0)}\n", stderr="")
                return mock.Mock(returncode=0, stdout="", stderr="")

            with (
                mock.patch.object(batch.analysis, "load_catalog", return_value={"Albums": [album]}),
                mock.patch.object(batch, "resolve_audio", return_value=root / "audio.mp3"),
                mock.patch.object(batch, "write_status", side_effect=capture_status),
                mock.patch.object(batch.subprocess, "run", side_effect=subprocess_result) as run_process,
            ):
                result = batch.run(make_args(root))

            self.assertEqual(result, 0)
            self.assertEqual(
                [call.args[0][call.args[0].index("--track") + 1] for call in run_process.call_args_list if call.args[0][2] == "analyze"],
                ["first", "second"],
            )
            final_status = json.loads(
                (root / "analysis" / "batches" / "latest.json").read_text(encoding="utf-8")
            )
            self.assertEqual(final_status["status"], "completed")
            self.assertEqual(final_status["totals"], {
                "all": 2, "pending": 0, "running": 0, "completed": 2, "failed": 0
            })
            self.assertEqual([track["slug"] for track in final_status["tracks"]], ["first", "second"])
            for track in final_status["tracks"]:
                self.assertEqual(track["status"], "completed")
                self.assertTrue(track["started_at"])
                self.assertTrue(track["completed_at"])
                self.assertTrue(track["run"])
                self.assertTrue(track["comparison"])
            transitions = [
                (snapshot["tracks"][0]["status"], snapshot["totals"]["running"], snapshot["totals"]["completed"])
                for snapshot in snapshots
            ]
            self.assertIn(("running", 1, 0), transitions)
            self.assertIn(("completed", 0, 1), transitions)
            self.assertTrue(final_status["completed_at"])

    def test_analysis_failure_does_not_prevent_later_tracks(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            album = make_album([make_track(1, "first"), make_track(2, "second")])
            run_path = root / "runs" / "second"
            run_path.mkdir(parents=True)
            calls = []
            snapshots = []
            original_write_status = batch.write_status

            def capture_status(path, status):
                if path.name == "status.json":
                    snapshots.append(copy.deepcopy(status))
                original_write_status(path, status)

            def subprocess_result(command, **_kwargs):
                calls.append(command)
                if command[2] == "analyze" and "--track" in command:
                    track = command[command.index("--track") + 1]
                    if track == "first":
                        return mock.Mock(returncode=1, stdout="", stderr="analysis failed")
                    return mock.Mock(returncode=0, stdout=f"{run_path}\n", stderr="")
                return mock.Mock(returncode=0, stdout="", stderr="")

            with (
                mock.patch.object(batch.analysis, "load_catalog", return_value={"Albums": [album]}),
                mock.patch.object(batch, "resolve_audio", return_value=root / "audio.mp3"),
                mock.patch.object(batch, "write_status", side_effect=capture_status),
                mock.patch.object(batch.subprocess, "run", side_effect=subprocess_result),
            ):
                result = batch.run(make_args(root))

            status = json.loads(
                (root / "analysis" / "batches" / "latest.json").read_text(encoding="utf-8")
            )
            self.assertEqual(result, 1)
            self.assertEqual(status["status"], "completed_with_errors")
            self.assertEqual(status["totals"]["failed"], 1)
            self.assertEqual(status["tracks"][0]["status"], "failed")
            self.assertIn("analysis failed", status["tracks"][0]["error"])
            self.assertTrue(status["tracks"][0]["started_at"])
            self.assertTrue(status["tracks"][0]["completed_at"])
            self.assertEqual(status["tracks"][1]["status"], "completed")
            self.assertEqual(len(calls), 3)
            first_running = next(
                snapshot for snapshot in snapshots
                if snapshot["tracks"][0]["status"] == "running"
            )
            first_failed = next(
                snapshot for snapshot in snapshots
                if snapshot["tracks"][0]["status"] == "failed"
            )
            self.assertEqual(
                first_running["totals"],
                {"all": 2, "pending": 1, "running": 1, "completed": 0, "failed": 0},
            )
            self.assertTrue(first_running["tracks"][0]["started_at"])
            self.assertNotIn("completed_at", first_running["tracks"][0])
            self.assertEqual(
                first_failed["totals"],
                {"all": 2, "pending": 1, "running": 0, "completed": 0, "failed": 1},
            )
            self.assertTrue(first_failed["tracks"][0]["completed_at"])

    def test_comparison_failure_is_recorded_without_failing_track_or_stopping_batch(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            album = make_album([make_track(1, "first"), make_track(2, "second")])
            run_paths = [root / "runs" / "first", root / "runs" / "second"]
            for path in run_paths:
                path.mkdir(parents=True)

            def subprocess_result(command, **_kwargs):
                if command[2] == "analyze":
                    return mock.Mock(returncode=0, stdout=f"{run_paths.pop(0)}\n", stderr="")
                if "first" in command:
                    return mock.Mock(returncode=1, stdout="", stderr="comparison failed")
                return mock.Mock(returncode=0, stdout="", stderr="")

            with (
                mock.patch.object(batch.analysis, "load_catalog", return_value={"Albums": [album]}),
                mock.patch.object(batch, "resolve_audio", return_value=root / "audio.mp3"),
                mock.patch.object(batch.subprocess, "run", side_effect=subprocess_result) as run_process,
            ):
                result = batch.run(make_args(root))

            status = json.loads(
                (root / "analysis" / "batches" / "latest.json").read_text(encoding="utf-8")
            )
            self.assertEqual(result, 0)
            self.assertEqual(status["status"], "completed")
            self.assertEqual([track["status"] for track in status["tracks"]], ["completed", "completed"])
            self.assertIn("comparison failed", status["tracks"][0]["comparison_error"])
            self.assertNotIn("comparison_error", status["tracks"][1])
            self.assertEqual(len(run_process.call_args_list), 4)


if __name__ == "__main__":
    unittest.main()
