# Wiki Rust migration assessment

**Issue:** [#254](https://github.com/willjasen/wallace-thrasher/issues/254)

## Decision

Implement `rust/wiki-tool` and make it the default for
`python/wiki_scrape_and_merge.py` when a built Rust binary is present. Preserve
the Python implementation as an explicit fallback with
`WIKI_TOOL_PYTHON=1`.

The Rust binary owns the CLI dispatch, wikitext parsing, snapshot operations,
scraping, comparison, reporting, migration, and merge safeguards. The Python
implementation remains available for compatibility and cutover rollback.

## Compatibility contract

The supported CLI commands and options are:

- `scrape`, including `--snapshot`, `--album`, `--track`, and `--force`
- `list-snapshots`
- `use`
- `compare`, including `--snapshot`, `--album`, `--track`, and `--threshold`
- `merge`, including `--snapshot`, `--album`, `--track`, `--dry-run`,
  `--speakers-only`, `--auto-threshold`, `--min-coverage`, and `--allow-stale`
- `report`, including `--snapshot`, `--album`, `--track`, and `--detail`
- `migrate`, including `--snapshot` and `--force`

Existing snapshot, comparison, cache, and backup JSON layouts remain external
contracts. Snapshot IDs must use a 13-digit Unix-millisecond prefix, network
failures must remain distinguishable from missing pages, and merge writes must
preserve approved-only changes, stale-source rejection, backups, and dry-run
behavior.

## Implementation approach

The Rust crate is organized with pure parsing and alignment functions in
`src/lib.rs` and CLI/filesystem/network orchestration in `src/main.rs`.

1. Wikitext parsing and page status use fixture tests for table and legacy pages.
2. Normalization, uncertainty handling, alignment, and speaker mapping are
   implemented as Rust functions.
3. Comparison and report JSON use the existing `format_version: 2` layout.
4. Snapshot discovery, selection, migration, and cache layouts preserve the
   `analysis/wiki/` directory contract.
5. HTTP scraping uses bounded retries and a 20-second timeout.
6. Merge writes retain stale-source rejection, backups, approved text actions,
   coverage thresholds, speaker-only mode, and dry-run behavior.

Future HTTP parity work should add mock fixtures that verify retry, timeout,
missing-page, and request-delay behavior without live wiki access.

## Runtime and build prerequisites

Python 3.10+ is the supported runtime for the current tool. It uses only the
Python standard library. Run its unit tests with:

```sh
python3 -m unittest -v python/test_wiki_scrape_and_merge.py
```

Rust stable is required. The Rust 1.85+ toolchain should build the crate.
Build and test it with:

```sh
cargo build --manifest-path rust/wiki-tool/Cargo.toml --release
cargo test --manifest-path rust/wiki-tool/Cargo.toml
```

## Fixtures and parity

`python/fixtures/wiki/` contains representative table and legacy wikitext plus
a timestamped subtitle fixture. Unit tests exercise fixture parsing and
alignment. Existing checked-in scrape and comparison archives provide additional
realistic Python behavior coverage but are not copied or rewritten during tests.

No representative workload currently demonstrates a CPU bottleneck. The existing
suite completes quickly and the dominant cost of `scrape` is bounded network
I/O. The migration should not claim a speed improvement without a reproducible
fixture/benchmark comparing equivalent workloads.

## Safe operation

Use `merge --dry-run` before a real merge. The merge command refuses stale
source JSON unless `--allow-stale` is explicitly supplied, and real merges
write a copy under `analysis/wiki/merge-backups/`.
