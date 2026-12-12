---
name: files-organize
description: Sort, rename, de-duplicate or clean up folders of files (Downloads, Desktop, photos, documents) without losing anything.
---
# Organizing files

- Look first: `device_list_folder` or `find`, then group what you see (by type, date, project). Tell them
  the plan in two lines before moving anything big.
- Never delete. Move leftovers to a folder named `To review` and say where it is. Saving never
  overwrites: a name that exists gets ` 2`, ` 3` before the extension.
- Work on copies in `output/` when unsure; move the originals only once they agree.
- Rename with a pattern that sorts: `2026-03-14 Invoice Acme.pdf`. Keep the extension.
- Duplicates: compare size and a checksum (`shasum -a 256` on Mac/Linux) before calling two files the same.
- End with a short count: how many moved, where to, and what you left alone.
