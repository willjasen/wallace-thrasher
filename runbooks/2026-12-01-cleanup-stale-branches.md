# Stale branch and worktree cleanup

Issue: [#318](https://github.com/willjasen/wallace-thrasher/issues/318)

## Objective and initial state
Inventory local Git worktrees and branches plus GitHub branches and pull request state. Remove verified stale worktrees and branches without losing uncommitted or unique work.

The primary checkout was clean on `codex/issue-240-json-3-2-0`; `origin/main` advanced one commit beyond it. Several `/private/tmp/wallace-thrasher-*` worktrees and retained GitHub branches were present.

## Actions and decisions
- Fetched and pruned `origin`, then checked each worktree's status and branch tracking.
- Checked GitHub pull request state for branches with associated merged PRs.
- Removed seven clean redundant worktrees: the agents-main, bigdecimal, Issue 254 Rust plan, PR 256, project-security-review, Sass converter, and detached main-retest worktrees.
- Removed eight local branches for completed work: agents-main, bigdecimal, Issue 250 sitemap tests, Issue 254 Rust plan, Sass converter, PR 256 conflicts, project-security-review, and meilisearch integration.
- Deleted 20 GitHub branches whose PRs were merged or whose tips were already integrated into `main`; GitHub confirmed each deletion.
- Preserved the issue-251 worktrees and the Unicode worktree because they contain uncommitted changes; preserved `codex/terminal-table-4` because it has a local commit ahead of its remote.
- Preserved `codex/jekyll-feed-0.18`, `codex/rubyzip-security-update`, and `willjasen-fix-issue-254` because each has a commit not in `origin/main` without enough evidence to discard it.
- Preserved the primary `main` worktree, the current Issue 240 checkout, and active or otherwise ambiguous branches.

## Verification and final state
- `git fetch --prune origin` completed after remote deletions.
- `git worktree list --porcelain` showed the expected retained worktrees, including the two modified Issue 251 trees, modified Unicode tree, and terminal-table tree with its extra local commit.
- `git branch -vv` and `git branch -r -vv` confirmed the deleted references are gone; the terminal-table remote is gone while its local branch and commit remain.
- Remaining remote branches include `main`, the preserved Jekyll feed branch, and the unmerged Issue 254 branch.
- No content changes were made in the preserved worktrees.
- The primary `main` worktree at `/private/tmp/wallace-thrasher-jekyll-feed-task` remains because Git refuses to remove the repository's primary worktree; its clean state was verified. The current workspace checkout remains untouched.
- Remaining work: none for the verified cleanup. Preserved work may be reviewed separately when its owner is clear.
