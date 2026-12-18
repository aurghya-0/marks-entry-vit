# marks-entry-vit

Windows-friendly Rust CLI for entering exam marks per batch.

Build: `cargo build --release` (Windows: `target\release\marks-entry-vit.exe`; SQLite is bundled, so only the MSVC build tools are needed).

Run it from any folder; it creates `marks.db` and one CSV per batch (`<batch>_<id>.csv`) there.
Menu: 1) enter marks (batch, students, questions, then student ID, name and marks per student), 2) view/re-export saved data, 3) exit.
