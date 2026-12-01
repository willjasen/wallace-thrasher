# Wiki metadata merger (Rust)

The `python/wiki_metadata_merge.py` entry point runs this Rust implementation
by default. The Python implementation remains available as an explicit fallback.
Tracking: [issue #292](https://github.com/willjasen/wallace-thrasher/issues/292).

## Prerequisites

- Rust/Cargo 1.85 or newer
- Python 3.10 or newer (entry point and fixture parity tests)
- `curl` (used for Fandom API requests)
- Network access to the Fandom wiki API

## Usage

From the repository root:

```bash
cargo build --locked --manifest-path rust/wiki_metadata_merge/Cargo.toml
python3 python/wiki_metadata_merge.py --dry-run
python3 python/wiki_metadata_merge.py --write
```

The entry point invokes `cargo run --quiet --locked` with the crate's manifest,
building as needed. Cargo must remain available at runtime; build or execution
failures are reported and never trigger a Python fallback. Run from any working
directory by providing the path to the Python script.

Set `WIKI_METADATA_MERGE_ROOT` to use an alternate project data root instead of
the repository root. This is useful for isolated CLI testing; the root must
contain `jekyll/assets/json/data.json` and any referenced transcript files.

To explicitly run the Python implementation instead:

```bash
WIKI_METADATA_MERGE_PYTHON=1 python3 python/wiki_metadata_merge.py --dry-run
WIKI_METADATA_MERGE_PYTHON=1 python3 python/wiki_metadata_merge.py --write
```

The write mode updates `jekyll/assets/json/data.json` atomically. Review a
dry-run report before writing.

## Tests

```bash
cargo test --manifest-path rust/wiki_metadata_merge/Cargo.toml
python3 -m unittest python/test_wiki_metadata_merge.py
```

The Rust fixture suite covers wiki parsing, organization classification,
explicit album/track usage, transcript loading, matching, atomic writes, and
merge behavior. Cross-language fixture tests compare both parser output and
generated metadata against the Python implementation. CLI integration tests
run the compiled executable against isolated fixture data and stubbed wiki
responses, covering dry-run/write behavior, Python parity, and input failures.

## Parity

An initial live
dataset mismatch traced to reading transcript files from the wrong directory.
After correcting the path, the live dry-run report matched Python across all
counters, including all 13 report values, 391 alias-track associations, and
160 organization-track associations.
