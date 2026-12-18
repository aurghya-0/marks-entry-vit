# marks-entry-vit

Windows-friendly Rust CLI for entering exam marks per batch.

Build: `cargo build --release` (Windows: `target\release\marks-entry-vit.exe`; SQLite is bundled, so only the MSVC build tools are needed).

Run it from any folder; it creates `marks.db` and one CSV per batch (`<batch>_<id>.csv`) there.
Menu: 1) enter marks (batch, students, questions, then roll number and marks per student), 2) view/re-export saved data, 3) exit.

## Releases

`.github/workflows/build.yml` builds the Windows exe on every push to `main` and on pull requests (download it from the run's Artifacts). Pushing a tag such as `v0.1.0` also publishes `marks-entry-vit.exe` as a GitHub Release.
