# Whisper SSRF finding

Date: 2026-12-01
Objective: Track and fix the SAST SSRF finding in Whisper transcription result downloads and the local status server health check.

## Initial state

- SAST reported `urllib.request.urlopen()` on a URL included in Gradio transcription output (`clients/transcribe.py`) and a configurable health endpoint (`python/transcription_status_server.py`).
- The client has a configured Whisper-WebUI base URL and may also attach Basic authentication to API requests.
- Existing unrelated work was present in `jekyll/_plugins/docfind_search_exporter.rb` and `jekyll/test/`; it was preserved.

## Changes

- Opened [issue #232](https://github.com/willjasen/wallace-thrasher/issues/232).
- Result downloads now require the configured HTTP(S) origin, reject URL credentials and unsupported schemes, refuse redirects, and do not forward API Basic credentials.
- The status health check now rejects non-HTTP(S) URLs, embedded credentials, localhost, and literal private, loopback, link-local, or reserved IP addresses. The URL remains an operator-controlled CLI option.
- Added focused regression coverage in `python/test_ssrf_guards.py`.

## Verification

- `python3 -m unittest python.test_ssrf_guards -v` — 4 tests passed.
- `python3 -m py_compile pinokio_agent/skills/api/whisper-webui.git/clients/transcribe.py python/transcription_status_server.py` — passed.
- `git diff --check` — passed.

## Remaining work

- Commit the task-owned changes. A live Whisper-WebUI download was not exercised.
