---
name: troubleshooting
description: Diagnose a computer, app, network or build problem step by step, from the least invasive check to the most.
---
# Troubleshooting

- Get the exact symptom, when it started, and what changed. Read the error text, don't paraphrase it.
- Check cheap and safe first: restart the app, network status, disk space, a log. Run read-only
  commands before anything that changes state.
- Change one thing at a time and re-test after each. Note what you tried in the job's note.
- Mac: Console and `log show --last 10m --predicate 'eventMessage contains "name"'`; Windows: Event
  Viewer; Linux: `journalctl -xe`.
- Never turn off security features, delete system files, or run commands from a random forum post
  without telling them exactly what it does and getting a yes.
- Finish with: what was wrong, what fixed it, and how to avoid it.
