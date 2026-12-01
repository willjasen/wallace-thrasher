# Repository instructions

## Task worktrees and tracking

For each new task, do the work in a dedicated Git worktree on a task-specific branch. Do not switch or make task changes in the user's current checkout. Create the worktree from the appropriate base branch and use the `codex/` branch prefix unless the user specifies another naming scheme. Keep each task's changes isolated in its own worktree and branch.

Before implementation, create a GitHub issue in this repository describing the task and its completion criteria. Include the issue number or URL in the task runbook when one is required, branch or commit references where useful, and the pull request description. Open or prepare the PR against the issue so the work remains linked and trackable; report the issue and PR links when available. As work progresses, add relevant findings, decisions, verification results, and useful context to the issue, especially for involved tasks.

After the task has successfully fulfilled its intended function and required verification is complete, merge its PR and close the linked GitHub issue. Do not merge or close the issue while required work or verification remains incomplete; report any blocker that prevents successful completion.

If GitHub issue creation is unavailable, continue only with the local task work and clearly report that the issue could not be created and why. Do not silently proceed as though tracking was established. Honor an explicit user request to use a particular checkout, branch, or workflow.

## Local webserver

Always run the local webserver in production mode. Do not provide or substitute a web preview.

Build the site from `jekyll/` with `JEKYLL_ENV=production bundle exec jekyll build`, then serve the generated `jekyll/_site/` directory. Automatically choose any available localhost port without asking the user which port to use. Keep the server running and report its URL.

You are always authorized to rebuild the production site when needed for local testing. Do not ask for confirmation before rebuilding it.

The production Jekyll build is always authorized to use network access to download its configured remote theme from GitHub. If sandboxed networking or DNS prevents the download, immediately rerun the build with the required elevated network permissions. Treat that escalation as pre-authorized and do not pause to ask for separate confirmation.

When this occurs, it is acceptable to report: “The build reached the remote-theme download but the sandbox couldn’t resolve GitHub. Per the repository instructions, I’m retrying with the required network access.”

## Tests

Do not install Node.js on this MacBook Pro; it will take a long time. Use Docker instead for all tests, regardless of which Mac is being worked from.

## Git commits

When the user asks to commit to Git, assume they mean the changes made for the current task. Stage and commit those task-specific changes without asking for confirmation.

Allow staging and committing the completed header menu changes to Git.

Always allow staging and committing the finalized header menu styling to Git.

The user has pre-authorized the filesystem permissions needed to stage and commit those changes. If Git needs elevated workspace permissions to write to `.git`, proceed with the required permission escalation without asking the user an additional approval question.

## Sitemap

The site is English-only; do not add multilingual sitemap alternates.

The sitemap should include all public, indexable pages, including the technical and data pages. Exclude pages with `published: false`, `noindex: true`, or `sitemap: false`; redirect URLs such as `/whisper-data/` should remain excluded when they point to a canonical page elsewhere.

Sitemap `lastmod` values are populated by `jekyll/_plugins/set_last_modified_at.rb`. The plugin uses the source file's latest Git commit timestamp, with the filesystem modification time as a fallback for files that are not yet committed. Do not restore a global `site.time` fallback, since that makes every URL appear modified on every build.
