//! Small JSON writer (no external crates) for tabular exports and query dumps.

use std::error::Error;

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_value(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return "null".into();
    }
    // Keep identifiers like "001" as strings; only emit real JSON numbers when
    // the text round-trips exactly (so leading zeros and "A" stay strings).
    if let Ok(n) = t.parse::<f64>() {
        if n.is_finite() && n.to_string() == t {
            return t.to_string();
        }
    }
    match t {
        "true" => "true".into(),
        "false" => "false".into(),
        _ => json_escape(raw),
    }
}

/// Renders headers + rows as a pretty-printed JSON array of objects.
pub fn table_to_json(headers: &[String], rows: &[Vec<String>]) -> String {
    let mut out = String::from("[\n");
    for (ri, row) in rows.iter().enumerate() {
        out.push_str("  {");
        let mut first = true;
        for (ci, header) in headers.iter().enumerate() {
            if header.trim().is_empty() {
                continue;
            }
            if !first {
                out.push_str(", ");
            }
            first = false;
            let value = row.get(ci).map(String::as_str).unwrap_or("");
            out.push_str(&format!("{}: {}", json_escape(header), json_value(value)));
        }
        out.push('}');
        if ri + 1 < rows.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("]\n");
    out
}

pub fn write_table_json(
    path: &str,
    headers: &[String],
    rows: &[Vec<String>],
) -> Result<String, Box<dyn Error>> {
    std::fs::write(path, table_to_json(headers, rows))?;
    Ok(path.to_string())
}
