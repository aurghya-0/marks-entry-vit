# marks-entry-vit

Windows-friendly Rust CLI for entering exam marks per batch.

Build: `cargo build --release` (Windows: `target\release\marks-entry-vit.exe`; SQLite is bundled, so only the MSVC build tools are needed).
Run tests: `cargo test`.

Full-screen terminal UI (ratatui). The marks database lives in your home folder at `~/vit-marks/marks.db`, while exports are written to the folder you run it from. It exports via a unified export menu (`x`, or `Ctrl+X` in Marks Query) offering CSV, PDF reports via Typst (keeps `.typ` only if `typst` is not installed on your `PATH`), and the VIT **FF: 876** acknowledgement form.

The color palette adapts to your terminal theme (light or dark, detected from the terminal background, with `COLORFGBG` as a hint). Press `t` on the main menu to toggle and remember the theme, override the detection with `MARKS_THEME=light` or `MARKS_THEME=dark`, use `NO_COLOR=1` for a monochrome UI, or `MARKS_ASCII=1` if your terminal can't render emoji.

## Project Structure

```text
src/
├── main.rs                 # Terminal setup and event loop
├── app.rs                  # App module root and public re-exports
├── app/
│   ├── model.rs            # Screens, modal/action types, setup state
│   ├── grid.rs             # Editable marks grid
│   ├── sort.rs             # Roll/total sort types and comparison helpers
│   ├── query.rs            # Marks query and student marksheet state
│   ├── analysis.rs         # Batch hub, consolidated sheet, CO attainment reports
│   ├── entry.rs            # Menu, setup, and marks entry handlers
│   ├── batches.rs          # Saved batches, assessment hub, consolidated view
│   ├── details.rs          # Inline exam-info editor (name, subject, type, schedule, sections)
│   ├── palette.rs          # Searchable command palette
│   ├── students.rs         # Individual student management
│   ├── sections.rs         # Manage menu, sections (roll ranges) and project groups
│   ├── subjects.rs         # Subject manager (name + code)
│   ├── modals.rs           # Per-question, CO, import, export, and FF:876 modals
│   ├── export.rs           # Export actions and file writers
│   ├── attainment.rs       # CO attainment screen handlers
│   ├── stats.rs            # Statistics screen handlers
│   └── tests.rs            # App/UI behavior tests
├── db.rs                   # Database module root and public re-exports
├── db/
│   ├── model.rs            # Shared database types and constants
│   ├── schema.rs           # Schema creation and migrations
│   ├── batches.rs          # Batch/assessment CRUD and marks updates
│   ├── sections.rs         # Batch sections (roll ranges) storage
│   ├── subjects.rs         # Subjects (name + code) storage and lookup
│   ├── groups.rs           # Project groups and student group assignments
│   ├── students.rs         # Roster CSV/TXT parsing and import
│   ├── csv_export.rs       # CSV export helpers and writers
│   ├── typst.rs            # Typst report generation and compilation
│   ├── ff876.rs            # FF:876 metadata persistence and Typst form export
│   └── tests.rs            # Database/export tests
├── ui.rs                   # UI module root and `draw` re-export
└── ui/
    ├── common.rs           # Shared palette/theme, glyphs, help lines, and layout helpers
    ├── render.rs           # Top-level frame, header, body, footer, and modals
    ├── menu.rs             # Main menu and setup screens
    ├── list.rs             # Saved batches list
    ├── batch.rs            # Batch assessment hub and consolidated marks
    ├── grid.rs             # Editable grid, averages, and overview panel
    ├── student.rs          # Student marksheet and marks query screens
    ├── attainment.rs       # CO attainment screen
    ├── stats.rs            # Statistics screen (histogram, gauges, average bars)
    ├── modals.rs           # Input and per-question modal renderers
    └── tests.rs            # Rendering tests
```

### Output Folder Layout

All exported files are automatically organized under `exports/` in the current directory (the database itself lives in `~/vit-marks/marks.db`):

```text
~/vit-marks/marks.db      # marks database (home folder)
exports/                  # created wherever you run the command
├── <Batch>/
│   ├── assessments/      # <exam>_<id>.csv, .typ, .pdf
│   ├── consolidated/     # <batch>_consolidated.csv, .typ, .pdf
│   ├── co_attainment/    # assessment_<id>_co_attainment.*, combined_co_attainment.*
│   ├── students/         # <roll>_marksheet.typ, .pdf
│   └── forms/            # FF876_acknowledgement.typ, .pdf
└── queries/              # marks_query.csv, .typ, .pdf
```

## Features

- **New entry**: batch name, number of students and questions, optional per-question max marks (`y` in setup opens a dedicated `Q1..Qn` max-marks editor, or press `Ctrl+M` anytime in `Entry`), an optional passing total threshold (totals below it are highlighted red), and an optional roster CSV/TXT (`PRN, Name, Roll Number` CSV or 1-roll-per-line TXT to pre-fill roll numbers), then fill a spreadsheet-style grid (roll number + marks per question, live totals). Every entry is saved to `marks.db` as you move off a cell, so nothing is lost if you quit or crash. `Tab`/`Enter` next cell, arrows move, `A` in a marks cell marks the student absent (shown as `A`, `Absent` in the total; typing a mark or Backspace undoes it), `Ctrl+Z` undoes cell/absent/row edits, `Ctrl+M` edits per-question max marks, `Ctrl+O` maps COs per question, `Ctrl+N`/`Ctrl+D` add/delete a row, `Ctrl+S` checks everything is filled in (and within max marks) and writes the CSV.
- **Multiple assessments per batch & Consolidated sheet**: inside Saved batches (`v`), open a batch (`Enter`) to view all its assessments (e.g., Mid Sem, Practicals, End Sem) sharing one imported roster (`u` → Import shared roster), grouped in the Batch Hub under their **Subject**. Assessments carry a **Subject** and a **Theory / Practical** type (set when adding one with `n`, or later in the inline exam info): the consolidated sheet keeps a mixed grand total and also shows the Theory and Practical breakdown when both types exist. Press `n` to add an assessment, `c` for the Consolidated Marks table (press `f` there to filter by subject), `x` to open the **Export menu** (assessment CSV/Typst, consolidated CSV/Typst, combined CO attainment CSV/Typst, or VIT **FF: 876** ESE answer-book viewing form), `u` to manage the batch, and `[`/`]` inside an assessment to switch between exams.
- **Sections (for practicals)**: press `u` → Sections in the Batch Hub to divide a batch into sections by roll-number ranges (start and end roll, e.g. `S1: 21BCE001 – 21BCE030`). The manager shows each section's student count and flags ranges that overlap. Sections are shared by every assessment in the batch; the grid shows each student's section, `[`/`]` jump between section starts while entering marks (`,`/`.` in Assessment Details), and the Section column is included in CSV/Typst exports.
- **Subjects with codes**: press `u` → Subjects in the Batch Hub to manage the batch's subjects (name + code, e.g. `Data Structures · DS201`). Assessments are grouped under their subject in the hub, a subject can be picked by name or code in Add Assessment or the inline exam info (`←`/`→` cycles through them there), and consolidated headers/exports use the subject label.
- **Exam info (one screen)**: on the assessment screen press `e` to edit the assessment name, subject, Theory/Practical type, exam date and from/to time, and which sections the exam covers (`S1, S3` or `1,3`; blank = all sections) inline, without leaving the screen. `Enter` on the grid starts marks entry, and `s` opens the selected student's marksheet. Restricting sections rebuilds the exam's student rows (marks are kept by roll number) and asks first when entered marks would be removed.
- **One exam settings panel**: `m` (max marks), `w` (weight), `p` (pass) and `c` (CO map) on the assessment screen all open the same tabbed panel instead of four separate modals. Edit across tabs and press `Enter` to save everything at once.
- **Roster merge**: re-importing a roster merges by roll number instead of replacing the shared list: existing students keep their sections and project groups, names/PRNs are updated, new students are appended, and blank assessments are refilled (respecting each exam's section selection).
- **Student management**: `u` → Students in the Batch Hub to add, edit (PRN/name) or delete a student without a CSV round-trip. Adding a student appends their row to the assessments that cover them; deleting removes their rows after confirmation.
- **Group subjects**: press `u` → Project groups in the Batch Hub to create project groups with a manually entered group number and a project title. Press `A` in the group manager to assign many students at once (Space toggles, `a`/`n` select all/none). In the grid a Group column appears where each student's group number is typed in manually; the selected student's group/project title is shown above the table, and `Ctrl+G` in Entry fills the current question with one common mark for the whole group, after which individuals can be adjusted. Group/Project columns are included in CSV/Typst exports; assignments are shared across the batch's assessments while marks stay individual per student.
- **Course Outcome (CO) Attainment**: tag questions with COs (`c` in Assessment Details or `Ctrl+O` in Entry) and press `a` on an assessment or in the Batch Hub / Consolidated view to calculate present-only attainment across all three views:
  - **Class Average & Avg %** (against combined max marks of questions mapped to that CO)
  - **Threshold Attainment** (`attained / present` count and `Attain %` meeting the batch target %, adjustable via `t` or `←`/`→` / `-`/`+` in 5% steps)
  - **NBA/OBE Attainment Level** (`Level 3` ≥ 70%, `Level 2` ≥ 60%, `Level 1` ≥ 50%, `Level 0` < 50%), plus overall average attainment and mean level gauges, per-CO attainment bars, with CSV/Typst export via `x`
- **Statistics screen**: press `v` in Assessment Details or Consolidated Marks for charts: a score-distribution histogram, pass-rate (or completion) gauge, median/high/low summary, and per-question or per-assessment average bars.
- **Marks query** (`m` on Main Menu, or `/` in Saved batches / Assessment view): multi-term search across Roll Number, PRN, Name, Batch, Assessment, Subject and exam type (every word must match somewhere), filter by batch, assessment/exam, subject, status (Passed, Below Pass, Marked, Absent, Pending) or total marks range, sort results, and jump directly into an assessment (`Enter`) or the selected student's marksheet (`s`, `Esc` returns to the query). `Delete` clears the focused filter, `Home`/`End` jump to the first/last row, `Ctrl+R` resets everything, and `Ctrl+X` opens the export menu for `marks_query.csv` / `marks_query.typ` (+ `.pdf`).
- **Student marksheet** (`s` on Main Menu, or `s` on any row in Assessment view): displays one student's marksheet privately (Name, PRN, Roll Number, question-wise marks/COs vs max, total, and Pass/Below Pass/Absent badge) without showing other students' scores, with Typst export via `x`.
- **Navigation & mouse**: arrows everywhere, `g`/`G` for the first/last row, `PgUp`/`PgDn` to page through long grids and lists, and mouse support (click a cell in the marks grid to jump to it, scroll with the wheel).
- **Command palette**: press `:` on any screen (or `/` where it is not already a shortcut) for a searchable list of the current screen's actions. Type to filter, `↑↓` select, `Enter` runs it, `Esc` closes.
- **Data safety**: the SQLite database runs in WAL mode (with `synchronous=NORMAL`), and before any schema upgrade it is copied to `marks.db.bak` next to the database.
- `Ctrl+C` quits. Unfinished batches show "N empty" in the list; open one and press `Enter` on the assessment to carry on.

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

## Install

### Homebrew (macOS / Linux)

```sh
brew install aurghya-0/tap/marks-entry-vit
```

### Debian / Ubuntu (apt)

```sh
echo "deb [trusted=yes] https://aurghya-0.github.io/marks-entry-vit stable main" | sudo tee /etc/apt/sources.list.d/marks-entry-vit.list
sudo apt update
sudo apt install marks-entry-vit
```

The apt repository is unsigned, hence `[trusted=yes]`. The `.deb` is also attached to every release for a manual `sudo dpkg -i marks-entry-vit_*.deb`.

### npm (GitHub Packages)

The packages live on the GitHub Packages npm registry. Add these lines to `~/.npmrc` (the token needs `read:packages`):

```ini
@aurghya-0:registry=https://npm.pkg.github.com
//npm.pkg.github.com/:_authToken=${GITHUB_TOKEN}
```

```sh
npm install -g @aurghya-0/marks-entry-vit
# or without installing:
npx @aurghya-0/marks-entry-vit
```


### Prebuilt binaries

Download the archive for your platform from the [Releases](https://github.com/aurghya-0/marks-entry-vit/releases) page (`windows-*.zip`, `linux-*.tar.gz`, `macos-*.tar.gz`), extract it and put `marks-entry-vit` on your `PATH`.

### From source

```sh
cargo install --git https://github.com/aurghya-0/marks-entry-vit
```

## Command line

The binary can jump straight into a screen:

```text
marks-entry-vit [options] [command]

new [name]                 Start a new batch (optionally pre-filled name)
list                       Open saved batches
batch <id|name>            Open the assessment hub of a batch
view <id|name>             Open assessment details
entry <id|name>            Open marks entry for an assessment
consolidated <id|name>     Open consolidated marks of a batch
attainment <id|name>       Open CO attainment for an assessment
export <id|name>           Open the export menu for an assessment
query [text]               Open marks query, optionally pre-filtered
student <text>             Open a student's marksheet (roll/PRN/name)
where                      Print the database path
help / version

--db <path>                Use a different database file
--theme <light|dark>       Force the UI theme for this run
```

`<id|name>` is a numeric id (a leading `#` is allowed) or a case-insensitive part of the batch or exam name when it matches a single entry, e.g. `marks-entry-vit entry 3` or `marks-entry-vit view CSDS-A`.

## Releases
`.github/workflows/build.yml` builds Windows, Linux and macOS binaries on every push to `main` and on pull requests (download them from the run's Artifacts). Pushing a tag such as `v0.1.0` publishes every platform archive, the `.deb` and a generated Homebrew formula as a GitHub Release, and updates the apt repository on `gh-pages`; if a `HOMEBREW_TAP_TOKEN` secret is configured, the `<owner>/homebrew-tap` repository is updated too.
