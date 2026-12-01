# terminal-table 4.1.0 upgrade assessment

## Objective and tracking

Assess issue [#242](https://github.com/willjasen/wallace-thrasher/issues/242): update `terminal-table` to 4.1.0 if compatible with the project's Jekyll dependency, and verify a production Docker build.

## Initial state

- Started from `origin/main` at `ae71dff7` in task branch `codex/terminal-table-4`.
- `jekyll/Gemfile.lock` pinned Jekyll 4.4.1 and terminal-table 3.0.2.
- Jekyll 4.4.1 declares `terminal-table >= 1.8, < 4.0`.
- RubyGems lists Jekyll 4.4.1 as latest; its released gemspec and current upstream gemspec retain the `< 4.0` bound.
- The runbook index on main links to several dependency runbooks that were not present in the checkout; existing runbooks were left untouched.

## Assessment

- Bundler rejects a direct `terminal-table = 4.1.0` dependency because of Jekyll's `< 4.0` constraint.
- Jekyll 4.4.1's profiler uses `t << :separator`. In terminal-table 4.1.0, `<< :separator` produces a regular data row; `t.add_separator` is required. A focused probe with 4.1.0 confirmed the output difference.
- Jekyll's `TERMINAL_TABLE_STYLES` hash assignment, `align_column`, and `to_s` APIs otherwise remain available. The changed separator behavior means overriding the declared bound without a compatible Jekyll change is not safe.
- No dependency files were changed. Revisit after Jekyll releases a version that updates its terminal-table constraint and profiler call, or if a maintained compatibility patch is adopted.

## Verification

Ran the production build in Docker using Ruby 3.3.10 and Bundler 2.6.3:

```sh
docker run --rm -v "$PWD:/workspace" -w /workspace/jekyll ruby:3.3.10-bookworm bash -lc 'gem install bundler -v 2.6.3 --no-document >/dev/null && bundle install >/dev/null && sh scripts/install-docfind.sh >/dev/null && DOCFIND_BIN="$HOME/.local/bin/docfind" JEKYLL_ENV=production bundle exec jekyll build'
```

Result: build succeeded, including docfind indexes for 71,535 subtitle documents and 3,267 speakers. Git timestamp lookups warned that the mounted container could not resolve the host worktree metadata; the build still completed. Sass emitted upstream `@import` deprecation warnings.

## Final state and follow-up

Issue #242 remains open because the requested upgrade cannot be resolved safely against released Jekyll 4.4.1. The production Docker build passed with the current lockfile. No task code or dependency changes are pending; this runbook records the compatibility investigation and build evidence.
