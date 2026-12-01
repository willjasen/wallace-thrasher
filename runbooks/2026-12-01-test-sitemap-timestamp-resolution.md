# Test sitemap timestamp resolution

Date: 2026-12-01
Objective: Add isolated tests for the sitemap and generated-track timestamp resolution required by [issue #250](https://github.com/willjasen/wallace-thrasher/issues/250).

## Initial state

- Created the task worktree from `origin/main` commit `ae71dff7` on `codex/issue-250-sitemap-tests`; left the existing dependency worktree untouched.
- Timestamp logic is in `jekyll/_plugins/set_last_modified_at.rb`; generated track pages call `Jekyll.track_timestamp` using `Track_JSONPath`.
- Existing Ruby tests use Minitest in `jekyll/test/`; there was no timestamp test file.

## Changes

- Added `jekyll/test/set_last_modified_at_test.rb` with temporary Git repositories for committed timestamps and untracked-file mtime fallback, a committed nested track JSON timestamp lookup, and a source guard against introducing `site.time` in the timestamp-related plugins.
- Captured the Jekyll hook callback in a minimal test stub so the post-read fallback is exercised without live site data or a Jekyll build.

## Verification

- `ruby jekyll/test/set_last_modified_at_test.rb` — 4 runs, 15 assertions, no failures or errors.
- `ruby -c jekyll/_plugins/set_last_modified_at.rb` — syntax OK.
- `git diff --check` — passed.

## Final state

- Test, runbook, and runbook index updates are task-owned on `codex/issue-250-sitemap-tests`.
- PR and merge status will be recorded after review and verification.
