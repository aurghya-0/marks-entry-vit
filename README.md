# marks-entry-vit

A terminal UI for entering, reviewing and exporting exam marks for VIT batches, built in Rust with ratatui and SQLite.

![Main Menu](assets/screenshots/01_main_menu.png)

## Features

- **Marks entry**: spreadsheet-style grid with roll numbers and per-question marks; per-question max marks, absent marking, undo, find-next-empty, column fill, spreadsheet paste, row add/delete, live totals and per-cell autosave.
- **Batches, subjects and rosters**: multiple assessments share one imported roster and are grouped under subjects; sections by roll range, project groups, student manager, exam schedule/type, and merge-on-reimport.
- **Consolidated marks**: subject-wise totals with per-subject status and grade, subject filter, sorting, grade bands/component pass marks via semester profiles, and a statistics screen.
- **Reports and exports**: CSV, JSON, Excel (`.xlsx`) and Typst (`.typ`, or `.pdf` when `typst` is installed) for assessments, consolidated marks, CO attainment, section results and student marksheets; also the VIT **FF: 876** acknowledgement form.
- **CO attainment and results**: map questions to COs, present-only attainment with adjustable target and NBA/OBE levels, plus per-section and per-project-group averages and pass rates.
- **Find anything**: marks query across students, batches, subjects and status; private single-student marksheet.
- **UI**: VIT Pune blue-and-white default theme with a pure black dark-mode background, plus `ocean`, `violet`, `paper` and `matrix` (green); press `t` on the main menu to cycle. A sidebar provides navigation on wide terminals (hidden when narrow), along with mouse clicks/scroll, `:` command palette, `?` shortcut help, and `Ctrl+C` quit confirmation.
- **Data safety**: SQLite at `~/vit-marks/marks.db` (WAL mode, with a backup before schema upgrades); exports go to `exports/<Batch>/...`.

## Screenshots

| Main Menu | Batch Assessments |
| :---: | :---: |
| ![Main Menu](assets/screenshots/01_main_menu.png) | ![Batch Assessments](assets/screenshots/02_batch_hub.png) |

| Assessment Details | Consolidated Marks |
| :---: | :---: |
| ![Assessment Details](assets/screenshots/03_assessment_view.png) | ![Consolidated Marks](assets/screenshots/04_consolidated.png) |

| Combined CO Attainment | Matrix Theme |
| :---: | :---: |
| ![CO Attainment](assets/screenshots/05_co_attainment.png) | ![Matrix Theme](assets/screenshots/06_matrix_menu.png) |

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

The apt repository is unsigned, hence `[trusted=yes]`; the `.deb` is also attached to every release.

### npm (GitHub Packages)

Add these lines to `~/.npmrc` (the token needs `read:packages`):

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

Build locally with `cargo build --release` (Windows: `target\release\marks-entry-vit.exe`; SQLite is bundled, so only MSVC build tools are needed). Run tests with `cargo test`.

## Command line

```text
marks-entry-vit [options] [command]

new [name]                        Start a new batch
list                              Open saved batches
batch <id|name>                   Open the assessment hub of a batch
view|entry|consolidated|attainment <id|name>
export <id|name>                  Export a batch without opening the UI
import roster <id|name> <file>    Import a roster CSV/TXT into a batch
query [text] [--json]             Open marks query; --json prints it instead
student <text>                    Open a student's marksheet (roll/PRN/name)
where                             Print the database path
help / version

--db <path>        Use a different database file
--theme <theme>    dark (VIT Blue & White, default), light (VIT Light), ocean, violet, paper or matrix
--format <fmt>     Export format: csv (default), typst, json or xlsx
--json             Print machine-readable JSON (query)
```

`<id|name>` is a numeric id (a leading `#` is allowed) or a case-insensitive part of the batch or exam name.

```sh
marks-entry-vit export CSDS-A --format xlsx   # every assessment + consolidated sheet
marks-entry-vit import roster CSDS-A students.csv
marks-entry-vit query 24BCE --json
```

## Exports and releases

Exports are written under `exports/` in the current folder: `<Batch>/` holds `assessments/`, `consolidated/`, `co_attainment/`, `results/`, `students/` and `forms/`, with query exports in `queries/`.

Every push to `main` and every pull request is built for Windows, Linux and macOS by GitHub Actions. Pushing a tag such as `v1.1.1` publishes every platform archive, the `.deb` and a generated Homebrew formula as a GitHub Release, and updates the apt repository on `gh-pages`; if a `HOMEBREW_TAP_TOKEN` secret is configured, the `<owner>/homebrew-tap` repository is updated too.
