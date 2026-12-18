# marks-entry-vit

Windows-friendly Rust CLI for entering exam marks per batch.

Build: `cargo build --release` (Windows: `target\release\marks-entry-vit.exe`; SQLite is bundled, so only the MSVC build tools are needed).

Full-screen terminal UI (ratatui). Run it from any folder; it creates `marks.db` and one CSV per batch (`<batch>_<id>.csv`) there.

- **New entry**: batch name, number of students and questions, then fill a spreadsheet-style grid (roll number + marks per question, live totals). `Tab`/`Enter` next cell, arrows move, `Ctrl+S` saves + exports CSV, `Ctrl+N`/`Ctrl+D` add/delete a row.
- **View saved batches**: browse, open, edit (`e`), export CSV (`x`) or delete (`d`) batches.
- `Ctrl+C` quits (asks first if there are unsaved marks).

## Releases

`.github/workflows/build.yml` builds the Windows exe on every push to `main` and on pull requests (download it from the run's Artifacts). Pushing a tag such as `v0.1.0` also publishes `marks-entry-vit.exe` as a GitHub Release.
