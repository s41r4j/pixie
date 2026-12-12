---
name: spreadsheets
description: Read, clean, summarise or build CSV, TSV and Excel data; make tables, totals and charts-ready files.
---
# Spreadsheets and tables

- CSV and TSV: read with `python3` (the `csv` module; `pandas` only if it's installed: check first).
  Look at the header and the first rows before assuming columns.
- Excel (.xlsx): `python3 -c "import openpyxl"` to test; if missing say so and offer CSV instead.
- Clean in a copy: trim spaces, fix dates to `YYYY-MM-DD`, keep the original untouched in `inbox/`.
- Summaries: state the row count, the columns used, and any rows you skipped and why. Round money to
  two decimals and say the currency.
- Write results to `output/` (CSV for data, Markdown for a short table in the note). Never overwrite
  their file; add `cleaned` to the name.
- Check one number by hand (a total or a count) before you report.
