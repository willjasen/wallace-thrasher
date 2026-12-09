# Runbooks

- [LiquidJS scanner finding assessment](2026-12-08-liquidjs-finding-assessment.md) — identifies the LiquidJS render-limit finding as not applicable to this Ruby/Jekyll repository and records dependency compatibility evidence for issue #321.
- [Stale branch and worktree cleanup](2026-12-01-cleanup-stale-branches.md) — records the verified local and GitHub cleanup for issue #318, including preserved work with uncommitted changes or unique commits.
- [Page-wide third-party analytics review](2026-12-01-page-wide-third-party-analytics.md) — documents the Cloudflare and Google analytics load paths, performance and privacy assessment, and follow-up decision criteria for issue #309.
- [Wiki Rust migration assessment](2026-12-01-wiki-rust-migration-assessment.md) — records the Rust rewrite evaluation, compatibility contract, and decision to retain Python for issue #254.
- [JSON 3.2.0 compatibility blocker](2026-12-01-json-3-2-0-compatibility-blocker.md) — documents why Jekyll 4.4.1 currently prevents the `json` 3.2.0 update requested by issue #240.
- [Bigdecimal dependency update](2026-12-01-bigdecimal-dependency-update.md) — updates `bigdecimal` to 4.1.3 for issue #239 and verifies the production Jekyll build in Docker.
- [Whisper SSRF finding](2026-12-01-whisper-ssrf-fix.md) — tracks issue #232 and URL validation for transcription downloads and status health checks.
- [SRT input validation](2026-12-01-srt-input-validation.md) — validates transcript import paths before reading or creating analysis output.
- [Rubyzip security update](2026-12-01-rubyzip-security-update.md) — updates `jekyll-remote-theme` and rubyzip to address bundle vulnerabilities.
- [Jekyll Sass converter upgrade](2026-12-01-jekyll-sass-converter-3-1-0.md) — moves from the `sassc` converter to `sass-embedded` and declares the Ruby 3.1 minimum.
- [Jekyll SEO tag security update](2026-12-01-jekyll-seo-tag-security-update.md) — updates the vulnerable `jekyll-seo-tag` dependency and verifies the production build.
- [Search Console indexing investigation](2026-10-12-search-console-indexing.md) — documents sitemap coverage, canonical links, and indexing investigation follow-up.
- [Sitemap timestamp tests](2026-12-01-test-sitemap-timestamp-resolution.md) — adds isolated coverage for Git timestamps, filesystem fallback, generated track JSON paths, and the absence of a `site.time` fallback for issue #250.
- [terminal-table 4.1.0 upgrade assessment](2026-12-01-terminal-table-upgrade.md) — tracks issue #242, checks Jekyll compatibility, and records the Docker production build result.
