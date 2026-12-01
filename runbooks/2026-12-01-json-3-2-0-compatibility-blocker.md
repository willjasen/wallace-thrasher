# JSON 3.2.0 compatibility blocker

Date: 2026-12-01
Objective: Update the locked Jekyll `json` dependency to 3.2.0 for [issue #240](https://github.com/willjasen/wallace-thrasher/issues/240), after verifying compatibility.

## Initial state

- Task branch `codex/issue-240-json-3-2-0` was created from GitHub `origin/main` at `2b1fb159`.
- `jekyll/Gemfile` allows `json >= 2.19.9`; the lockfile selected `json` 2.21.2 and Jekyll 4.4.1.
- Existing Docker Compose configuration has no Jekyll build service. Ruby 3.3.10 with Bundler 2.6.3 is available as a container image.

## Investigation

- Ran `bundle update json` in a Ruby 3.3.10 container. Bundler resolved `json` to 2.21.2 and left the lockfile unchanged.
- Installed the locked bundle in Docker and inspected Jekyll's gem specification: Jekyll 4.4.1 requires `json ~> 2.6`.
- Confirmed `~> 2.6` excludes 3.2.0; forcing `json` 3.2.0 without changing Jekyll would make the bundle invalid.
- The Gemfile's lower bound is not the blocker. The dependency constraint comes from Jekyll itself, so compatibility requires a Jekyll release or other supported dependency change that permits JSON 3.

## Verification and remaining work

- Docker bundle installation passed with the current lockfile: 16 Gemfile dependencies and 41 gems installed.
- The explicit compatibility check failed as expected: Jekyll 4.4.1's `~> 2.6` requirement does not accept 3.2.0.
- The production build against `json` 3.2.0 cannot be run with this bundle until the Jekyll constraint is resolved. No dependency files were changed; the requested lockfile update and acceptance build remain blocked.
