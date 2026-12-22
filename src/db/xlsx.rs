//! A tiny XLSX writer: an Office Open XML workbook packed into an uncompressed
//! (stored) ZIP archive. No external crates are needed for the few files Excel reads.

use std::error::Error;

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Minimal ZIP archive with stored (uncompressed) entries.
struct Zip {
    data: Vec<u8>,
    central: Vec<u8>,
    entries: u16,
}

impl Zip {
    fn new() -> Self {
        Self { data: Vec::new(), central: Vec::new(), entries: 0 }
    }

    fn add(&mut self, name: &str, content: &str) {
        let bytes = content.as_bytes();
        let crc = crc32(bytes);
        let size = bytes.len() as u32;
        let offset = self.data.len() as u32;
        let name = name.as_bytes();
        let name_len = name.len() as u16;
        let push16 = |v: u16, out: &mut Vec<u8>| out.extend_from_slice(&v.to_le_bytes());
        let push32 = |v: u32, out: &mut Vec<u8>| out.extend_from_slice(&v.to_le_bytes());

        // Local file header.
        let d = &mut self.data;
        push32(0x0403_4b50, d);
        push16(20, d);
        push16(0, d);
        push16(0, d);
        push16(0, d);
        push16(0x21, d);
        push32(crc, d);
        push32(size, d);
        push32(size, d);
        push16(name_len, d);
        push16(0, d);
        d.extend_from_slice(name);
        d.extend_from_slice(bytes);

        // Central directory record.
        let c = &mut self.central;
        push32(0x0201_4b50, c);
        push16(20, c);
        push16(20, c);
        push16(0, c);
        push16(0, c);
        push16(0, c);
        push16(0x21, c);
        push32(crc, c);
        push32(size, c);
        push32(size, c);
        push16(name_len, c);
        push16(0, c);
        push16(0, c);
        push16(0, c);
        push16(0, c);
        push32(0, c);
        push32(offset, c);
        c.extend_from_slice(name);
        self.entries += 1;
    }

    fn finish(mut self) -> Vec<u8> {
        let cd_offset = self.data.len() as u32;
        let cd_size = self.central.len() as u32;
        let entries = self.entries;
        self.data.extend_from_slice(&self.central);
        self.data.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        self.data.extend_from_slice(&0u16.to_le_bytes());
        self.data.extend_from_slice(&0u16.to_le_bytes());
        self.data.extend_from_slice(&entries.to_le_bytes());
        self.data.extend_from_slice(&entries.to_le_bytes());
        self.data.extend_from_slice(&cd_size.to_le_bytes());
        self.data.extend_from_slice(&cd_offset.to_le_bytes());
        self.data.extend_from_slice(&0u16.to_le_bytes());
        self.data
    }
}

fn xml_escape(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '"' => "&quot;".to_string(),
            '\'' => "&apos;".to_string(),
            c if (c as u32) < 0x20 && c != '\n' && c != '\r' && c != '\t' => ' '.to_string(),
            c => c.to_string(),
        })
        .collect()
}

fn col_name(mut index: usize) -> String {
    let mut out = String::new();
    loop {
        out.insert(0, (b'A' + (index % 26) as u8) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    out
}

fn sheet_xml(headers: &[String], rows: &[Vec<String>]) -> String {
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>",
    );
    let all = std::iter::once(headers).chain(rows.iter().map(|r| r.as_slice()));
    for (ri, row) in all.enumerate() {
        let r = ri + 1;
        s.push_str(&format!("<row r=\"{r}\">"));
        for (ci, value) in row.iter().enumerate() {
            if value.is_empty() {
                continue;
            }
            let style = if ri == 0 { " s=\"1\"" } else { "" };
            s.push_str(&format!(
                "<c r=\"{}{}\" t=\"inlineStr\"{style}><is><t xml:space=\"preserve\">{}</t></is></c>",
                col_name(ci),
                r,
                xml_escape(value)
            ));
        }
        s.push_str("</row>");
    }
    s.push_str("</sheetData></worksheet>");
    s
}

fn sheet_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\') { ' ' } else { c })
        .collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() {
        "Sheet1".into()
    } else {
        cleaned.chars().take(31).collect()
    }
}

/// Writes an `.xlsx` workbook with one sheet (headers in a bold first row).
pub fn write_table_xlsx(
    path: &str,
    name: &str,
    headers: &[String],
    rows: &[Vec<String>],
) -> Result<String, Box<dyn Error>> {
    let mut zip = Zip::new();
    zip.add(
        "[Content_Types].xml",
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>\
         <Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>\
         <Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>\
         </Types>",
    );
    zip.add(
        "_rels/.rels",
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>\
         </Relationships>",
    );
    zip.add(
        "xl/workbook.xml",
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
             xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
             <sheets><sheet name=\"{}\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>",
            xml_escape(&sheet_name(name))
        ),
    );
    zip.add(
        "xl/_rels/workbook.xml.rels",
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/>\
         <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
         </Relationships>",
    );
    zip.add(
        "xl/styles.xml",
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
         <fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts>\
         <fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills>\
         <borders count=\"1\"><border/></borders>\
         <cellStyleXfs count=\"1\"><xf/></cellStyleXfs>\
         <cellXfs count=\"2\"><xf fontId=\"0\"/><xf fontId=\"1\"/></cellXfs>\
         </styleSheet>",
    );
    zip.add("xl/worksheets/sheet1.xml", &sheet_xml(headers, rows));
    let bytes = zip.finish();
    std::fs::write(path, bytes)?;
    Ok(path.to_string())
}
