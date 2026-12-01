import importlib.util
import unittest
from pathlib import Path
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[1]
CLIENT_PATH = ROOT / "pinokio_agent/skills/api/whisper-webui.git/clients/transcribe.py"
SERVER_PATH = ROOT / "python/transcription_status_server.py"


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


client = load_module("whisper_transcribe", CLIENT_PATH)
status_server = load_module("transcription_status_server", SERVER_PATH)


class SSRFGuardTests(unittest.TestCase):
    def setUp(self):
        self.http = client.HttpClient("https://whisper.example:8443/base", username="user", password="secret")

    def test_external_download_allows_same_origin(self):
        class Response:
            status = 200

            def __enter__(self):
                return self

            def __exit__(self, *_args):
                return False

            def read(self):
                return b"srt"

        with patch.object(client.urllib.request, "build_opener") as build_opener:
            build_opener.return_value.open.return_value = Response()
            self.assertEqual(self.http.get_external("https://whisper.example:8443/gradio_api/file=x"), b"srt")
            request = build_opener.return_value.open.call_args.args[0]
            self.assertNotIn("Authorization", request.headers)

    def test_external_download_rejects_other_origins(self):
        for url in ("http://127.0.0.1/admin", "https://evil.example/x", "file:///etc/passwd", "https://user@whisper.example:8443/x"):
            with self.subTest(url=url), self.assertRaises(client.WhisperWebUIError):
                self.http.get_external(url)

    def test_external_download_rejects_redirects(self):
        with patch.object(client.urllib.request, "build_opener") as build_opener:
            build_opener.return_value.open.side_effect = client.urllib.error.HTTPError(
                "https://whisper.example:8443/file", 302, "Found", {"Location": "http://127.0.0.1/"}, None
            )
            with self.assertRaisesRegex(client.WhisperWebUIError, "redirected"):
                self.http.get_external("https://whisper.example:8443/file")

    def test_status_health_rejects_private_addresses(self):
        for url in ("http://127.0.0.1:7860", "http://10.0.0.5", "file:///etc/passwd", "http://user@host.example"):
            with self.subTest(url=url):
                self.assertFalse(status_server.whisper_health(url)["online"])


if __name__ == "__main__":
    unittest.main()
