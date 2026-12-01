# Wiki metadata merger (Rust)

This is an opt-in Rust implementation of `python/wiki_metadata_merge.py`.
It implements the Python CLI's `--dry-run` and `--write` behavior and shared
classification concepts. Python remains the reference implementation until
fixture and full live-dataset parity are demonstrated.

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
explicit album/track usage, matching, and merge behavior. The fixture parity
test compares Rust parser output with the Python parser.

## Compatibility decision

Keep both implementations alongside each other initially. The fixture suite
matches the Python parser, but the first live-dataset dry run differed
materially from Python (Rust reported 47 alias-track associations versus
Python's 391). The difference makes this port not replacement-ready.

The Rust tool does not provide enough demonstrated benefit for this
low-frequency offline import to justify replacing the Python script. Reevaluate
only after root-cause parity work and repeated representative live-workload
timings show Rust is materially faster or easier to operate.
