---
name: git-workflow
description: Everyday git tasks: status, branches, commits, undoing mistakes, resolving conflicts, writing commit messages.
---
# Git, carefully

- Start with `git status -sb` and `git log --oneline -5`. Never guess the branch.
- Commit only when asked. Message: a short imperative first line, a blank line, then why.
- Undo safely: `git restore <file>` for unstaged edits, `git revert <sha>` for pushed commits.
  Do not use `reset --hard`, `clean -f`, or `push --force` without an explicit yes for that exact command.
- Conflicts: show the conflicting hunks, explain both sides in a line each, propose the merge, and
  run the tests after.
- Never commit secrets (`.env`, keys, tokens). If one was committed, tell them to rotate it; removing
  it from history doesn't make it safe.
