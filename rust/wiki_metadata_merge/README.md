# Wiki metadata merger (Rust)

This is an opt-in Rust implementation of `python/wiki_metadata_merge.py`.
It implements the Python CLI's `--dry-run` and `--write` behavior and shared
classification concepts. Python remains the reference implementation.
Tracking: [issue #255](https://github.com/willjasen/wallace-thrasher/issues/255).

## Prerequisites

- Rust/Cargo 1.85 or newer
- Python 3.10 or newer (fixture parity tests only)
- `curl` (used for Fandom API requests)
- Network access to the Fandom wiki API

## Usage

From the repository root:

```bash
cargo run --manifest-path rust/wiki_metadata_merge/Cargo.toml -- --dry-run
cargo run --manifest-path rust/wiki_metadata_merge/Cargo.toml -- --write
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
generated metadata against the Python implementation.

## Compatibility decision

Keep both implementations alongside each other initially. An initial live
dataset mismatch traced to reading transcript files from the wrong directory.
After correcting the path, the live dry-run report matched Python across all
counters, including all 13 report values, 391 alias-track associations, and
160 organization-track associations.

The Rust tool does not provide enough demonstrated benefit for this
low-frequency offline import to justify replacing the Python script. Reevaluate
only if repeated representative live-workload timings show Rust is materially
faster or easier to operate.
