---
name: code-review
description: Review a diff, file or repo for bugs, risks and unclear code, with findings ranked and specific.
---
# Reviewing code

- Read the change in context: `git diff`, `git log -5`, then the files around it. Run the tests
  and linter if the project has them and say what you ran.
- Report only what you can point at: file and line, what goes wrong, with what input. Skip taste.
- Rank: bugs and data loss, then security, then missing tests, then clarity.
- For each finding give a small fix or a question, not a rewrite.
- Say what you did not check (not run, no tests, a platform you can't try).
- Don't change files unless they asked you to; if they did, change the minimum and re-run the tests.
