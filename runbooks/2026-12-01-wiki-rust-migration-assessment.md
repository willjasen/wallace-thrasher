# Wiki Rust migration assessment

**Issue:** [#254](https://github.com/willjasen/wallace-thrasher/issues/254)

## Decision

Keep `python/wiki_scrape_and_merge.py` as the canonical implementation. Do not
replace or duplicate it with a Rust CLI at this time.

The current Python implementation already uses only the standard library and
the workload is dominated by network requests and guarded filesystem writes,
not CPU-bound parsing. Rewriting it would add build/runtime prerequisites and
create a second behavior oracle for wikitext parsing, snapshot layouts,
alignment review, merge backups, and stale-source safeguards. No measured
benefit currently warrants that maintenance and migration cost.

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

## Implementation approach for a future Rust port

If repeated measurement shows a Rust implementation is warranted, use
incremental vertical slices behind a compatibility wrapper:

1. Port and freeze fixture tests for wikitext parsing and page status.
2. Port normalization, subtitle alignment, uncertainty handling, and speaker
   mapping.
3. Port comparison and report serialization.
4. Port snapshot discovery, selection, migration, and cache layouts.
5. Port mocked HTTP scraping and merge writes, with backup/dry-run parity.
6. Cut over only after normalized outputs, exit codes, errors, and fixtures
   match Python. Keep Python as a fallback until the parity gate is complete.

The Rust crate should expose pure parsing/alignment functions separately from
HTTP and filesystem side effects. Network fixtures should validate retry,
timeout, missing-page, and request-delay behavior without live wiki access.

## Runtime and build prerequisites

Python 3.10+ is the supported runtime for the current tool. It uses only the
Python standard library. Run its unit tests with:

```sh
python3 -m unittest -v python/test_wiki_scrape_and_merge.py
```

A future Rust phase would require Rust stable; pinning a minimum toolchain and
producing a reproducible lockfile would be part of the implementation.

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
