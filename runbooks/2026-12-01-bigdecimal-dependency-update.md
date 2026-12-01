# Bigdecimal dependency update

Date: 2026-12-01
Objective: Update the locked Jekyll `bigdecimal` dependency to 4.1.3 for [issue #239](https://github.com/willjasen/wallace-thrasher/issues/239).

## Initial state

- GitHub `origin/main` was at `093db4c7`; the pre-existing checkout branch was older and had unrelated local exporter/test changes.
- A separate worktree was created from synced `origin/main` on `codex/bigdecimal-4-1-3` to preserve those changes.
- `jekyll/Gemfile` declares `bigdecimal` without a version constraint. The lockfile held 3.1.9.
- Docker Compose has no Jekyll build service. Ruby 3.3.10 and Bundler 2.6.3 were used in a Debian-based Ruby container; a persistent Docker volume cached installed gems.

## Changes

- Ran `bundle update bigdecimal` in the Ruby 3.3.10 container, updating only `jekyll/Gemfile.lock` from 3.1.9 to 4.1.3.
- Kept the Gemfile constraint unchanged.

## Verification

- Container `bundle exec ruby` reported `BigDecimal::VERSION` 4.1.3.
- `JEKYLL_ENV=production bundle exec jekyll build` passed in Docker and generated `jekyll/_site/index.html`.
- Installed the repository-pinned docfind CLI inside the container and mounted the repository Git metadata read-only so the complete production build could run with its configured plugins.
- Rebased the task branch onto `origin/main` commit `7bf0f0c5` after GitHub advanced; the production Docker build passed again against that updated dependency bundle.
- `git diff --check` passed.

## Final state

- The task branch is based on the fetched `origin/main` state and contains only the lockfile update and this runbook/index entry.
- No changes were made to the original checkout's pre-existing exporter modification or untracked test file.
