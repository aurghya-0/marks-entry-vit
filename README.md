# marks-entry-vit

Windows-friendly Rust CLI for entering exam marks per batch.

Build: `cargo build --release` (Windows: `target\release\marks-entry-vit.exe`; SQLite is bundled, so only the MSVC build tools are needed).

Full-screen terminal UI (ratatui). Run it from any folder; it creates `marks.db` and exports via a unified export menu (`x`, or `Ctrl+X` in Marks Query) offering CSV, printable Typst `.typ` reports (auto-compiled to `.pdf` if `typst` is installed on your `PATH`), and the VIT **FF: 876** acknowledgement form.

- **New entry**: batch name, number of students and questions, optional per-question max marks (`y` in setup opens a dedicated `Q1..Qn` max-marks editor, or press `Ctrl+M` anytime in `Entry`), an optional passing total threshold (totals below it are highlighted red), and an optional roster CSV/TXT (`PRN, Name, Roll Number` CSV or 1-roll-per-line TXT to pre-fill roll numbers), then fill a spreadsheet-style grid (roll number + marks per question, live totals). Every entry is saved to `marks.db` as you move off a cell, so nothing is lost if you quit or crash. `Tab`/`Enter` next cell, arrows move, `A` in a marks cell marks the student absent (shown as `A`, `Absent` in the total; typing a mark or Backspace undoes it), `Ctrl+Z` undoes cell/absent/row edits, `Ctrl+M` edits per-question max marks, `Ctrl+O` maps COs per question, `Ctrl+N`/`Ctrl+D` add/delete a row, `Ctrl+S` checks everything is filled in (and within max marks) and writes the CSV.
- **Multiple assessments per batch & Consolidated sheet**: inside Saved batches (`v`), open a batch (`Enter`) to view all its assessments (e.g., Mid Sem, Practicals, End Sem) sharing one imported roster (`i`). Press `n` to add an assessment (with optional per-question max marks & weightage/scaling), `m` to edit per-question max marks, `w` to scale/weight totals, `c` for the Consolidated Marks table, `x` to open the **Export menu** (assessment CSV/Typst, consolidated CSV/Typst, combined CO attainment CSV/Typst, or VIT **FF: 876** ESE answer-book viewing form with per-batch saved metadata), and `[`/`]` inside an assessment to switch between exams.
- **Course Outcome (CO) Attainment**: tag questions with COs (`c` in Assessment Details or `Ctrl+O` in Entry) and press `a` on an assessment or in the Batch Hub / Consolidated view to calculate present-only attainment across all three views:
  - **Class Average & Avg %** (against combined max marks of questions mapped to that CO)
  - **Threshold Attainment** (`attained / present` count and `Attain %` meeting the batch target %, adjustable via `t` or `←`/`→` / `-`/`+` in 5% steps)
  - **NBA/OBE Attainment Level** (`Level 3` ≥ 70%, `Level 2` ≥ 60%, `Level 1` ≥ 50%, `Level 0` < 50%), plus overall average attainment and mean level, with CSV/Typst export via `x`
- **Marks query** (`m` on Main Menu, or `/` in Saved batches / Assessment view): search across assessments by Roll Number, PRN, or Name, filter by assessment, pass/fail/absent status, or total marks range, sort results, jump directly into an assessment (`Enter`), or open the export menu (`Ctrl+X`) for `marks_query.csv` / `marks_query.typ` (+ `.pdf`).
- **Student marksheet** (`s` on Main Menu, or `Enter`/`s` on any row in Assessment view): displays one student's marksheet privately (Name, PRN, Roll Number, question-wise marks/COs vs max, total, and Pass/Below Pass/Absent badge) without showing other students' scores, with Typst export via `x`.
- `Ctrl+C` quits. Unfinished batches show "N empty" in the list; open one and press `e` to carry on.

## Screenshots

| Main Menu | Batch Assessments Hub |
| :---: | :---: |
| ![Main Menu](assets/screenshots/01_main_menu.png) | ![Batch Assessments Hub](assets/screenshots/02_batch_hub.png) |

| Assessment Details (COs, Per-Q Max & Averages) | Consolidated Batch Marks |
| :---: | :---: |
| ![Assessment Details](assets/screenshots/03_assessment_view.png) | ![Consolidated Marks](assets/screenshots/04_consolidated.png) |

| Combined CO Attainment |
| :---: |
| ![CO Attainment](assets/screenshots/05_co_attainment.png) |

## Releases

`.github/workflows/build.yml` builds the Windows exe on every push to `main` and on pull requests (download it from the run's Artifacts). Pushing a tag such as `v0.1.0` also publishes `marks-entry-vit.exe` as a GitHub Release.
