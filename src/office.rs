//! Word, Excel and PowerPoint files: reading them as text the model can work
//! with, and making new ones from a short description.
//!
//! - Excel: read every sheet with its values and formulas; write new
//!   workbooks with formulas, formats, frozen headers, widths and charts; edit
//!   cells of an existing workbook while keeping its formatting.
//! - Word: read headings, paragraphs, lists and tables; write documents with
//!   headings, paragraphs (with **bold** and *italic*), lists, tables and page breaks.
//! - PowerPoint: read every slide's text in order; write decks of title and
//!   bullet slides.
//!
//! Formulas are written as formulas. Their results are worked out by the
//! spreadsheet app when the file is opened.

use quick_xml::events::Event;
use quick_xml::Reader;
use serde_json::Value;
use std::io::{Cursor, Read, Write};
use std::path::Path;

const MOST_ROWS: usize = 400;
const MOST_COLS: usize = 40;

pub fn is_office(path: &Path) -> bool {
    matches!(
        ext(path).as_str(),
        "docx" | "xlsx" | "xlsm" | "xls" | "ods" | "pptx" | "csv" | "tsv" | "zip" | "epub"
    ) || is_legacy(path)
}

/// Older and other office formats, read by converting a copy with LibreOffice.
pub fn is_legacy(path: &Path) -> bool {
    matches!(
        ext(path).as_str(),
        "doc" | "ppt" | "rtf" | "odt" | "odp" | "pages" | "key" | "wpd"
    )
}

fn ext(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// The text of an Office file, laid out for reading.
pub fn read(path: &Path) -> Result<String, String> {
    match ext(path).as_str() {
        "docx" => read_docx(path),
        "xlsx" | "xlsm" | "xls" | "ods" => read_sheets(path),
        "pptx" => read_pptx(path),
        "csv" | "tsv" => std::fs::read_to_string(path).map_err(|e| e.to_string()),
        "zip" => list_zip(path),
        "epub" => read_epub(path),
        other => Err(format!(".{other} files are not read as documents")),
    }
}

/// Any office file, the older formats included (through LibreOffice).
pub async fn read_any(path: &Path) -> Result<String, String> {
    if !is_legacy(path) {
        return read(path);
    }
    let to = if matches!(ext(path).as_str(), "ppt" | "odp" | "key") {
        "pptx"
    } else {
        "docx"
    };
    let (bytes, _) = convert(path, to).await?;
    let tmp = std::env::temp_dir().join(format!("hashgentic-read-{}.{to}", std::process::id()));
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    let r = read(&tmp);
    let _ = std::fs::remove_file(&tmp);
    r
}

/// The entries of a ZIP file, with their sizes.
fn list_zip(path: &Path) -> Result<String, String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| "not a valid ZIP file".to_string())?;
    let mut out = format!("{} entries:\n", z.len());
    for i in 0..z.len().min(2000) {
        if let Ok(e) = z.by_index(i) {
            let name = e
                .name()
                .map(|n| n.into_owned())
                .unwrap_or_else(|_| String::from_utf8_lossy(e.name_raw()).into_owned());
            out.push_str(&format!("{name}  ({})\n", crate::tools::human(e.size())));
        }
    }
    Ok(out)
}

/// An EPUB book's text, chapter by chapter, in reading order.
fn read_epub(path: &Path) -> Result<String, String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| "not a valid EPUB file".to_string())?;
    let mut names: Vec<String> = (0..z.len())
        .filter_map(|i| z.by_index(i).ok().and_then(|e| e.name().ok().map(|n| n.into_owned())))
        .filter(|n| n.ends_with(".xhtml") || n.ends_with(".html") || n.ends_with(".htm"))
        .collect();
    names.sort();
    let mut out = String::new();
    for n in names {
        let mut s = String::new();
        if z.by_name(&n).map(|mut e| e.read_to_string(&mut s)).is_ok() {
            out.push_str(&html2text::from_read(s.as_bytes(), 100).unwrap_or_default());
            out.push('\n');
        }
    }
    Ok(out)
}

/// A copy of `path` converted to the format `to` (pdf, docx, xlsx, pptx, csv,
/// html, odt and so on) with LibreOffice; the original is not changed.
pub async fn convert(path: &Path, to: &str) -> Result<(Vec<u8>, String), String> {
    let to = to.trim().trim_start_matches('.').to_lowercase();
    if to.is_empty() || !to.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("give the format to convert to, like pdf or docx".into());
    }
    let Some(office) = soffice() else {
        return Err("converting files needs LibreOffice, which is not installed here".into());
    };
    let dir = std::env::temp_dir().join(format!("hashgentic-convert-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("out")).map_err(|e| e.to_string())?;
    let name = path.file_name().ok_or("no file name")?;
    let copy = dir.join(name);
    std::fs::copy(path, &copy).map_err(|e| e.to_string())?;
    let profile = format!("file://{}", dir.join("profile").to_string_lossy().replace('\\', "/"));
    let run = tokio::process::Command::new(office)
        .arg(format!("-env:UserInstallation={profile}"))
        .args(["--headless", "--norestore", "--convert-to", &to, "--outdir"])
        .arg(dir.join("out"))
        .arg(&copy)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .status();
    let ok = matches!(tokio::time::timeout(std::time::Duration::from_secs(180), run).await, Ok(Ok(s)) if s.success());
    let made = std::fs::read_dir(dir.join("out"))
        .ok()
        .and_then(|mut d| d.next())
        .and_then(|e| e.ok())
        .map(|e| e.path());
    let result = match (ok, made) {
        (true, Some(p)) => std::fs::read(&p).map_err(|e| e.to_string()).map(|b| {
            let summary = format!("{} converted to .{to}", name.to_string_lossy());
            (b, summary)
        }),
        _ => Err(format!(
            "LibreOffice could not convert {} to .{to}",
            name.to_string_lossy()
        )),
    };
    let _ = std::fs::remove_dir_all(&dir);
    result
}

fn zip_part(path: &Path, name: &str) -> Result<String, String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| "not a valid Office file".to_string())?;
    let mut part = z
        .by_name(name)
        .map_err(|_| format!("{name} is missing from the file"))?;
    let mut s = String::new();
    part.read_to_string(&mut s).map_err(|e| e.to_string())?;
    Ok(s)
}

fn local<N: AsRef<[u8]> + ?Sized>(name: &N) -> &[u8] {
    let name = name.as_ref();
    match name.iter().position(|b| *b == b':') {
        Some(i) => &name[i + 1..],
        None => name,
    }
}

fn text_of(t: &quick_xml::events::BytesText) -> String {
    let raw = AsRef::<str>::as_ref(t).to_string();
    quick_xml::escape::unescape(&raw).map(|c| c.to_string()).unwrap_or(raw)
}

/// The character an entity like `amp` or `#8226` stands for.
fn entity(r: &quick_xml::events::BytesRef) -> String {
    let name = AsRef::<str>::as_ref(r).to_string();
    match name.as_str() {
        "amp" => "&".into(),
        "lt" => "<".into(),
        "gt" => ">".into(),
        "quot" => "\"".into(),
        "apos" => "'".into(),
        n => {
            let code = n
                .strip_prefix("#x")
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| n.strip_prefix('#').and_then(|d| d.parse().ok()));
            code.and_then(char::from_u32).map(String::from).unwrap_or_default()
        }
    }
}

fn attr(e: &quick_xml::events::BytesStart, key: &[u8]) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| local(a.key.as_ref()) == key)
        .map(|a| a.value.to_string())
}

// ── Word ──────────────────────────────────────────────────────────────────

fn read_docx(path: &Path) -> Result<String, String> {
    let xml = zip_part(path, "word/document.xml")?;
    let mut r = Reader::from_str(&xml);
    let mut out = String::new();
    let mut para = String::new();
    let mut style = String::new();
    let mut listed = false;
    let mut in_text = false;
    let mut cell = String::new();
    let mut row: Vec<String> = Vec::new();
    let mut table_depth = 0usize;
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => match local(e.name().as_ref()) {
                b"p" => {
                    para.clear();
                    style.clear();
                    listed = false;
                }
                b"pStyle" => style = attr(&e, b"val").unwrap_or_default(),
                b"numPr" => listed = true,
                b"t" => in_text = true,
                b"tab" => para.push('\t'),
                b"br" => para.push('\n'),
                b"tbl" => table_depth += 1,
                b"tr" => row.clear(),
                b"tc" => cell.clear(),
                _ => {}
            },
            Ok(Event::Text(t)) if in_text => para.push_str(&text_of(&t)),
            Ok(Event::GeneralRef(r)) if in_text => para.push_str(&entity(&r)),
            Ok(Event::End(e)) => match local(e.name().as_ref()) {
                b"t" => in_text = false,
                b"p" => {
                    if table_depth > 0 {
                        if !cell.is_empty() {
                            cell.push(' ');
                        }
                        cell.push_str(para.trim());
                    } else {
                        let lower = style.to_lowercase();
                        let line = if let Some(n) = lower.strip_prefix("heading") {
                            format!(
                                "{} {}",
                                "#".repeat(n.parse::<usize>().unwrap_or(1).clamp(1, 6)),
                                para.trim()
                            )
                        } else if lower == "title" {
                            format!("# {}", para.trim())
                        } else if listed || lower.contains("list") {
                            format!("- {}", para.trim())
                        } else {
                            para.trim().to_string()
                        };
                        out.push_str(&line);
                        out.push('\n');
                    }
                }
                b"tc" => row.push(cell.replace('|', "/")),
                b"tr" => {
                    out.push_str(&format!("| {} |\n", row.join(" | ")));
                }
                b"tbl" => {
                    table_depth = table_depth.saturating_sub(1);
                    out.push('\n');
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("the document could not be read: {e}")),
            _ => {}
        }
    }
    // Collapse runs of empty lines.
    let mut tidy = String::new();
    let mut blank = 0;
    for l in out.lines() {
        if l.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        tidy.push_str(l);
        tidy.push('\n');
    }
    Ok(tidy)
}

/// Splits `**bold**` and `*italic*` into runs.
fn runs(text: &str, size: Option<usize>, bold_all: bool) -> Vec<docx_rs::Run> {
    let mut out = Vec::new();
    let mut rest = text;
    let make = |t: &str, b: bool, i: bool| {
        let mut r = docx_rs::Run::new().add_text(t).fonts(doc_font());
        if b || bold_all {
            r = r.bold();
        }
        if i {
            r = r.italic();
        }
        if let Some(s) = size {
            r = r.size(s);
        }
        r
    };
    while !rest.is_empty() {
        let next_b = rest.find("**");
        let next_i = rest.find('*').filter(|&i| Some(i) != next_b);
        match (next_b, next_i) {
            (Some(b), _) if next_i.is_none_or(|i| b <= i) => {
                let after = &rest[b + 2..];
                if let Some(end) = after.find("**") {
                    if b > 0 {
                        out.push(make(&rest[..b], false, false));
                    }
                    out.push(make(&after[..end], true, false));
                    rest = &after[end + 2..];
                    continue;
                }
                out.push(make(rest, false, false));
                break;
            }
            (_, Some(i)) => {
                let after = &rest[i + 1..];
                if let Some(end) = after.find('*') {
                    if i > 0 {
                        out.push(make(&rest[..i], false, false));
                    }
                    out.push(make(&after[..end], false, true));
                    rest = &after[end + 1..];
                    continue;
                }
                out.push(make(rest, false, false));
                break;
            }
            _ => {
                out.push(make(rest, false, false));
                break;
            }
        }
    }
    out
}

/// One font for the whole document, so titles, text and tables match in Word
/// and in LibreOffice alike.
fn doc_font() -> docx_rs::RunFonts {
    const F: &str = "Calibri";
    docx_rs::RunFonts::new().ascii(F).hi_ansi(F).cs(F).east_asia(F)
}

// The library brings its own numbered list under id 1, and the first
// definition of an id wins, so ours keep well clear of it.
const BULLETS: usize = 100;
const NUMBERS: usize = 101;

/// A Word document from blocks: heading, paragraph, bullets, numbered, table, page_break.
pub fn write_docx(spec: &Value) -> Result<(Vec<u8>, String), String> {
    use docx_rs::*;
    let blocks = spec["blocks"].as_array().ok_or("blocks must be a list")?;
    let mut doc = Docx::new()
        .default_fonts(doc_font())
        .default_size(22)
        .default_line_spacing(LineSpacing::new().after(160).line(264).line_rule(LineSpacingType::Auto))
        .add_abstract_numbering(
            AbstractNumbering::new(BULLETS).add_level(
                Level::new(
                    0,
                    Start::new(1),
                    NumberFormat::new("bullet"),
                    LevelText::new("\u{2022}"),
                    LevelJc::new("left"),
                )
                .indent(Some(720), Some(SpecialIndentType::Hanging(360)), None, None),
            ),
        )
        .add_numbering(Numbering::new(BULLETS, BULLETS))
        .add_abstract_numbering(
            AbstractNumbering::new(NUMBERS).add_level(
                Level::new(
                    0,
                    Start::new(1),
                    NumberFormat::new("decimal"),
                    LevelText::new("%1."),
                    LevelJc::new("left"),
                )
                .indent(Some(720), Some(SpecialIndentType::Hanging(360)), None, None),
            ),
        );
    let mut counts = (0, 0, 0);
    let mut lists = NUMBERS;
    if let Some(t) = spec["title"].as_str() {
        doc = doc.add_paragraph(
            runs(t, Some(48), true).into_iter().fold(
                Paragraph::new()
                    .style("Title")
                    .line_spacing(LineSpacing::new().after(240)),
                |p, r| p.add_run(r),
            ),
        );
    }
    for b in blocks {
        let text = b["text"].as_str().unwrap_or("");
        match b["type"].as_str().unwrap_or("paragraph") {
            "heading" => {
                let level = b["level"].as_u64().unwrap_or(1).clamp(1, 4) as usize;
                let size = [36, 30, 26, 24][level - 1];
                let p = runs(text, Some(size), true).into_iter().fold(
                    Paragraph::new()
                        .style(&format!("Heading{level}"))
                        .keep_next(true)
                        .line_spacing(LineSpacing::new().before(240).after(120)),
                    |p, r| p.add_run(r),
                );
                doc = doc.add_paragraph(p);
                counts.0 += 1;
            }
            "bullets" | "numbered" => {
                let numbered = b["type"] == "numbered";
                let id = if numbered {
                    // Each numbered list starts again at 1.
                    lists += 1;
                    doc = doc.add_numbering(Numbering::new(lists, NUMBERS));
                    lists
                } else {
                    BULLETS
                };
                for item in b["items"].as_array().into_iter().flatten() {
                    let t = item.as_str().unwrap_or("");
                    let p = runs(t, None, false).into_iter().fold(
                        Paragraph::new().numbering(NumberingId::new(id), IndentLevel::new(0)),
                        |p, r| p.add_run(r),
                    );
                    doc = doc.add_paragraph(p);
                    counts.1 += 1;
                }
            }
            "table" => {
                let rows = b["rows"].as_array().ok_or("a table needs rows")?;
                let header = b["header"].as_bool().unwrap_or(true);
                let mut trs = Vec::new();
                for (ri, row) in rows.iter().enumerate() {
                    let cells = row
                        .as_array()
                        .ok_or("each table row is a list of cells")?
                        .iter()
                        .map(|c| {
                            let t = match c {
                                Value::String(s) => s.clone(),
                                Value::Null => String::new(),
                                other => other.to_string(),
                            };
                            let mut cell = TableCell::new().add_paragraph(
                                runs(&t, None, header && ri == 0)
                                    .into_iter()
                                    .fold(Paragraph::new().line_spacing(LineSpacing::new().after(0)), |p, r| {
                                        p.add_run(r)
                                    }),
                            );
                            if header && ri == 0 {
                                cell = cell.shading(Shading::new().fill("E8E4DC"));
                            }
                            cell
                        })
                        .collect();
                    trs.push(TableRow::new(cells));
                }
                doc = doc.add_table(
                    Table::new(trs)
                        .width(5000, WidthType::Pct)
                        .margins(TableCellMargins::new().margin(80, 120, 80, 120)),
                );
                doc = doc.add_paragraph(Paragraph::new());
                counts.2 += 1;
            }
            "page_break" => doc = doc.add_paragraph(Paragraph::new().add_run(Run::new().add_break(BreakType::Page))),
            _ => {
                let mut p = runs(text, None, false)
                    .into_iter()
                    .fold(Paragraph::new(), |p, r| p.add_run(r));
                match b["align"].as_str() {
                    Some("center") => p = p.align(AlignmentType::Center),
                    Some("right") => p = p.align(AlignmentType::Right),
                    _ => {}
                }
                doc = doc.add_paragraph(p);
            }
        }
    }
    let mut buf = Cursor::new(Vec::new());
    doc.build()
        .pack(&mut buf)
        .map_err(|e| format!("the document could not be made: {e}"))?;
    Ok((
        buf.into_inner(),
        format!(
            "Word document: {} headings, {} list items, {} tables",
            counts.0, counts.1, counts.2
        ),
    ))
}

// ── Excel ─────────────────────────────────────────────────────────────────

/// A number written as text, like "1200", "-3.5" or "1,250.00", as a number.
/// Text a spreadsheet would keep as text is left alone: codes with leading
/// zeros ("00123"), phone numbers, dates, words.
pub fn as_number(t: &str) -> Option<f64> {
    let s = t.trim();
    if s.is_empty() || s.len() > 20 {
        return None;
    }
    let body = s.strip_prefix('-').unwrap_or(s);
    let digits: String = body.chars().filter(|c| *c != ',').collect();
    let int = digits.split('.').next().unwrap_or("");
    if int.len() > 1 && int.starts_with('0') {
        return None;
    }
    // Thousands commas only in their proper places.
    if body.contains(',') {
        let whole = body.split('.').next().unwrap_or("");
        let groups: Vec<&str> = whole.split(',').collect();
        if groups[0].is_empty() || groups[0].len() > 3 || groups[1..].iter().any(|g| g.len() != 3) {
            return None;
        }
    }
    if digits.chars().all(|c| c.is_ascii_digit() || c == '.')
        && digits.chars().filter(|c| *c == '.').count() <= 1
        && digits.chars().any(|c| c.is_ascii_digit())
    {
        s.replace(',', "").parse().ok()
    } else {
        None
    }
}

/// `col` (0-based) as letters: 0 is A, 26 is AA.
pub fn col_name(mut col: u32) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'A' + (col % 26) as u8);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).expect("ascii")
}

/// `A1` as (row, col), both 0-based.
pub fn parse_cell(r: &str) -> Option<(u32, u16)> {
    let r = r.trim().replace('$', "");
    let letters: String = r.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    let digits = &r[letters.len()..];
    if letters.is_empty() || digits.is_empty() {
        return None;
    }
    let mut col: u32 = 0;
    for c in letters.to_ascii_uppercase().chars() {
        col = col * 26 + (c as u32 - 'A' as u32 + 1);
    }
    let row: u32 = digits.parse().ok()?;
    Some((row.checked_sub(1)?, (col - 1) as u16))
}

fn read_sheets(path: &Path) -> Result<String, String> {
    use calamine::{open_workbook_auto, Data, Reader as _};
    let mut wb = open_workbook_auto(path).map_err(|e| format!("the workbook could not be read: {e}"))?;
    let mut out = String::new();
    for name in wb.sheet_names().to_vec() {
        let Ok(range) = wb.worksheet_range(&name) else { continue };
        let (h, w) = range.get_size();
        let start = range.start().unwrap_or((0, 0));
        out.push_str(&format!(
            "## Sheet \"{name}\": {h} rows x {w} columns, from {}{}\n",
            col_name(start.1),
            start.0 + 1
        ));
        for (ri, row) in range.rows().enumerate().take(MOST_ROWS) {
            let cells: Vec<String> = row
                .iter()
                .enumerate()
                .take(MOST_COLS)
                .filter(|(_, c)| !matches!(c, Data::Empty))
                .map(|(ci, c)| {
                    let v = match c {
                        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
                        Data::DateTime(d) => d.to_string(),
                        other => other.to_string(),
                    };
                    format!("{}{}={v}", col_name(start.1 + ci as u32), start.0 as usize + ri + 1)
                })
                .collect();
            if !cells.is_empty() {
                out.push_str(&cells.join("  "));
                out.push('\n');
            }
        }
        if h > MOST_ROWS || w > MOST_COLS {
            out.push_str(&format!("... more cells than shown ({h} rows x {w} columns)\n"));
        }
        if let Ok(f) = wb.worksheet_formula(&name) {
            let fs: Vec<String> = f
                .cells()
                .filter(|(_, _, v)| !v.is_empty())
                .take(300)
                .map(|(r, c, v)| {
                    let (fr, fc) = f.start().unwrap_or((0, 0));
                    format!("{}{} = ={v}", col_name(fc + c as u32), fr as usize + r + 1)
                })
                .collect();
            if !fs.is_empty() {
                out.push_str("Formulas:\n");
                out.push_str(&fs.join("\n"));
                out.push('\n');
            }
        }
        out.push('\n');
    }
    Ok(out)
}

/// A new workbook: sheets with rows of cells (a cell starting with `=` is a
/// formula), a bold header row, frozen header, number formats per column,
/// column widths and charts.
pub fn write_xlsx(spec: &Value) -> Result<(Vec<u8>, String), String> {
    use rust_xlsxwriter::*;
    let mut wb = Workbook::new();
    let sheets = spec["sheets"].as_array().ok_or("sheets must be a list")?;
    let (mut cells, mut formulas, mut charts) = (0usize, 0usize, 0usize);
    let header_fmt = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0xE8E4DC))
        .set_border_bottom(FormatBorder::Thin);
    for s in sheets {
        let name = s["name"].as_str().unwrap_or("Sheet1");
        let ws = wb.add_worksheet();
        ws.set_name(name).map_err(|e| format!("sheet name {name}: {e}"))?;
        let header = s["header"].as_bool().unwrap_or(true);
        let formats: Vec<(u16, Format)> = s["number_formats"]
            .as_object()
            .map(|m| {
                m.iter()
                    .filter_map(|(col, f)| {
                        let c = parse_cell(&format!("{col}1"))?.1;
                        Some((c, Format::new().set_num_format(f.as_str()?)))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let fmt_for = |c: u16| formats.iter().find(|(fc, _)| *fc == c).map(|(_, f)| f.clone());
        for (ri, row) in s["rows"].as_array().into_iter().flatten().enumerate() {
            let r = ri as u32;
            for (ci, v) in row.as_array().into_iter().flatten().enumerate() {
                let c = ci as u16;
                let head = header && ri == 0;
                let f = if head { Some(header_fmt.clone()) } else { fmt_for(c) };
                let res = match (v, &f) {
                    (Value::String(t), _) if t.starts_with('=') => {
                        formulas += 1;
                        match f {
                            Some(f) => ws.write_formula_with_format(r, c, Formula::new(t), &f),
                            None => ws.write_formula(r, c, Formula::new(t)),
                        }
                    }
                    (Value::Number(n), Some(f)) => ws.write_number_with_format(r, c, n.as_f64().unwrap_or(0.0), f),
                    (Value::Number(n), None) => ws.write_number(r, c, n.as_f64().unwrap_or(0.0)),
                    (Value::Bool(b), _) => ws.write_boolean(r, c, *b),
                    (Value::Null, _) => continue,
                    (Value::String(t), Some(f)) if as_number(t).is_some() => {
                        ws.write_number_with_format(r, c, as_number(t).expect("number"), f)
                    }
                    (Value::String(t), None) if as_number(t).is_some() => {
                        ws.write_number(r, c, as_number(t).expect("number"))
                    }
                    (Value::String(t), Some(f)) => ws.write_string_with_format(r, c, t, f),
                    (Value::String(t), None) => ws.write_string(r, c, t),
                    (other, _) => ws.write_string(r, c, other.to_string()),
                };
                res.map_err(|e| format!("{name}!{}{}: {e}", col_name(c as u32), r + 1))?;
                cells += 1;
            }
        }
        if header && s["freeze_header"].as_bool().unwrap_or(true) {
            let _ = ws.set_freeze_panes(1, 0);
        }
        ws.autofit();
        if let Some(widths) = s["column_widths"].as_object() {
            for (col, wv) in widths {
                if let (Some((_, c)), Some(w)) = (parse_cell(&format!("{col}1")), wv.as_f64()) {
                    let _ = ws.set_column_width(c, w);
                }
            }
        }
        for ch in s["charts"].as_array().into_iter().flatten() {
            let kind = match ch["type"].as_str().unwrap_or("column") {
                "bar" => ChartType::Bar,
                "line" => ChartType::Line,
                "pie" => ChartType::Pie,
                "area" => ChartType::Area,
                "scatter" => ChartType::Scatter,
                "doughnut" => ChartType::Doughnut,
                _ => ChartType::Column,
            };
            let mut chart = Chart::new(kind);
            for series in ch["series"].as_array().into_iter().flatten() {
                let values = series["values"]
                    .as_str()
                    .ok_or("each series needs values, like Sheet1!$B$2:$B$13")?;
                let sr = chart.add_series().set_values(values);
                if let Some(cat) = series["categories"].as_str() {
                    sr.set_categories(cat);
                }
                if let Some(n) = series["name"].as_str() {
                    sr.set_name(n);
                }
            }
            if let Some(t) = ch["title"].as_str() {
                chart.title().set_name(t);
            }
            let (r, c) = parse_cell(ch["at"].as_str().unwrap_or("H2")).unwrap_or((1, 7));
            ws.insert_chart(r, c, &chart).map_err(|e| format!("chart: {e}"))?;
            charts += 1;
        }
    }
    let bytes = wb
        .save_to_buffer()
        .map_err(|e| format!("the workbook could not be made: {e}"))?;
    Ok((
        bytes,
        format!(
            "Excel workbook: {} sheets, {cells} cells, {formulas} formulas, {charts} charts",
            sheets.len()
        ),
    ))
}

/// Changes cells of an existing workbook, keeping everything else as it is.
pub fn edit_xlsx(path: &Path, edits: &Value) -> Result<(Vec<u8>, String), String> {
    let mut book =
        umya_spreadsheet::reader::xlsx::read(path).map_err(|e| format!("the workbook could not be read: {e}"))?;
    let list = edits.as_array().ok_or("edits must be a list")?;
    let (mut values, mut formulas) = (0, 0);
    for e in list {
        let sheet = e["sheet"].as_str().ok_or("each edit names its sheet")?;
        if book.sheet_by_name_mut(sheet).is_err() {
            if e["create_sheet"].as_bool().unwrap_or(false) {
                book.new_sheet(sheet).map_err(|err| format!("sheet {sheet}: {err}"))?;
            } else {
                return Err(format!("there is no sheet called {sheet}; set create_sheet to add it"));
            }
        }
        let ws = book.sheet_by_name_mut(sheet).map_err(|err| err.to_string())?;
        let cell = e["cell"].as_str().ok_or("each edit names its cell, like B7")?;
        parse_cell(cell).ok_or_else(|| format!("{cell} is not a cell like B7"))?;
        let c = ws.cell_mut(cell.replace('$', "").as_str());
        match &e["value"] {
            Value::String(s) if s.starts_with('=') => {
                c.set_formula(&s[1..]);
                formulas += 1;
            }
            Value::String(s) if as_number(s).is_some() => {
                c.set_value_number(as_number(s).expect("number"));
                values += 1;
            }
            Value::String(s) => {
                c.set_value_string(s.clone());
                values += 1;
            }
            Value::Number(n) => {
                c.set_value_number(n.as_f64().unwrap_or(0.0));
                values += 1;
            }
            Value::Bool(b) => {
                c.set_value_bool(*b);
                values += 1;
            }
            Value::Null => {
                c.set_value_string("");
                values += 1;
            }
            other => {
                c.set_value_string(other.to_string());
                values += 1;
            }
        }
    }
    let mut buf = Cursor::new(Vec::new());
    umya_spreadsheet::writer::xlsx::write_writer(&book, &mut buf)
        .map_err(|e| format!("the workbook could not be saved: {e}"))?;
    Ok((
        buf.into_inner(),
        format!("Excel workbook edited: {values} values and {formulas} formulas set, formatting kept"),
    ))
}

/// Sets up a LibreOffice profile that works out every formula when a file
/// is opened (by default it keeps the values saved in the file).
fn force_recalculation(profile: &Path) -> Result<(), String> {
    let user = profile.join("user");
    std::fs::create_dir_all(&user).map_err(|e| e.to_string())?;
    std::fs::write(
        user.join("registrymodifications.xcu"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<oor:items xmlns:oor="http://openoffice.org/2001/registry" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
<item oor:path="/org.openoffice.Office.Calc/Formula/Load"><prop oor:name="OOXMLRecalcMode" oor:op="fuse"><value>0</value></prop></item>
<item oor:path="/org.openoffice.Office.Calc/Formula/Load"><prop oor:name="ODFRecalcMode" oor:op="fuse"><value>0</value></prop></item>
</oor:items>
"#,
    )
    .map_err(|e| e.to_string())
}

/// LibreOffice's program, when installed.
fn soffice() -> Option<std::path::PathBuf> {
    let mut c: Vec<std::path::PathBuf> = vec![
        "/Applications/LibreOffice.app/Contents/MacOS/soffice".into(),
        "/usr/bin/soffice".into(),
        "/usr/bin/libreoffice".into(),
        "/usr/local/bin/soffice".into(),
        "/snap/bin/libreoffice".into(),
        r"C:\Program Files\LibreOffice\program\soffice.exe".into(),
        r"C:\Program Files (x86)\LibreOffice\program\soffice.exe".into(),
    ];
    if let Some(paths) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&paths) {
            c.push(d.join(if cfg!(windows) { "soffice.exe" } else { "soffice" }));
        }
    }
    c.into_iter().find(|p| p.is_file())
}

/// Works out every formula of a workbook with LibreOffice, on a copy in a
/// scratch folder, and reports each formula's result and every error.
pub async fn recalculate(path: &Path) -> Result<String, String> {
    use calamine::{open_workbook_auto, Data, Reader as _};
    let Some(office) = soffice() else {
        return Err("LibreOffice is not installed, so formulas cannot be worked out here; Excel works them out when the file is opened".into());
    };
    let dir = std::env::temp_dir().join(format!("hashgentic-recalc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("out")).map_err(|e| e.to_string())?;
    let copy = dir.join("book.xlsx");
    std::fs::copy(path, &copy).map_err(|e| e.to_string())?;
    force_recalculation(&dir.join("profile"))?;
    let profile = format!("file://{}", dir.join("profile").to_string_lossy().replace('\\', "/"));
    let run = tokio::process::Command::new(office)
        .arg(format!("-env:UserInstallation={profile}"))
        .args([
            "--headless",
            "--norestore",
            "--calc",
            "--convert-to",
            "xlsx",
            "--outdir",
        ])
        .arg(dir.join("out"))
        .arg(&copy)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .status();
    let status = tokio::time::timeout(std::time::Duration::from_secs(120), run).await;
    let worked = dir.join("out").join("book.xlsx");
    let result = match status {
        Ok(Ok(s)) if s.success() && worked.exists() => {
            let mut original = open_workbook_auto(path).map_err(|e| e.to_string())?;
            let mut done = open_workbook_auto(&worked).map_err(|e| e.to_string())?;
            let mut out = String::new();
            let mut errors = 0;
            for name in original.sheet_names().to_vec() {
                let Ok(f) = original.worksheet_formula(&name) else {
                    continue;
                };
                let Ok(v) = done.worksheet_range(&name) else { continue };
                let (fr, fc) = f.start().unwrap_or((0, 0));
                for (r, c, formula) in f.cells().filter(|(_, _, x)| !x.is_empty()).take(400) {
                    let (row, col) = (fr + r as u32, fc + c as u32);
                    let value = v.get_value((row, col)).cloned().unwrap_or(Data::Empty);
                    let shown = match &value {
                        Data::Error(e) => {
                            errors += 1;
                            format!("ERROR {e:?}")
                        }
                        Data::Empty => "(empty)".into(),
                        other => other.to_string(),
                    };
                    out.push_str(&format!(
                        "{name}!{}{} = {formula}  ->  {shown}\n",
                        col_name(col),
                        row + 1
                    ));
                }
            }
            // Numbers kept as text count as zero in formulas: name them.
            let mut text_numbers = Vec::new();
            for name in original.sheet_names().to_vec() {
                if let Ok(r) = original.worksheet_range(&name) {
                    let (sr, sc) = r.start().unwrap_or((0, 0));
                    for (ri, row) in r.rows().enumerate() {
                        for (ci, cell) in row.iter().enumerate() {
                            if let Data::String(t) = cell {
                                if as_number(t).is_some() && text_numbers.len() < 40 {
                                    text_numbers.push(format!(
                                        "{name}!{}{}",
                                        col_name(sc + ci as u32),
                                        sr as usize + ri + 1
                                    ));
                                }
                            }
                        }
                    }
                }
            }
            let warn = if text_numbers.is_empty() {
                String::new()
            } else {
                format!(
                    "WARNING: these cells hold numbers stored as text, which formulas count as 0: {}. Write them as numbers.\n",
                    text_numbers.join(", ")
                )
            };
            if out.is_empty() {
                Ok(format!("{warn}The workbook has no formulas."))
            } else {
                Ok(format!("{warn}{errors} formulas give an error.\n{out}"))
            }
        }
        Ok(_) => Err("LibreOffice could not work out the workbook".into()),
        Err(_) => Err("LibreOffice took more than two minutes and was stopped".into()),
    };
    let _ = std::fs::remove_dir_all(&dir);
    result
}

// ── PowerPoint ────────────────────────────────────────────────────────────

fn read_pptx(path: &Path) -> Result<String, String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| "not a valid PowerPoint file".to_string())?;
    let mut slides: Vec<(usize, String)> = (0..z.len())
        .filter_map(|i| {
            let n = z.by_index(i).ok()?.name().ok()?.into_owned();
            let num = n.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?.parse().ok()?;
            Some((num, n))
        })
        .collect();
    slides.sort();
    let mut out = String::new();
    for (num, name) in slides {
        let mut xml = String::new();
        z.by_name(&name)
            .map_err(|e| e.to_string())?
            .read_to_string(&mut xml)
            .map_err(|e| e.to_string())?;
        out.push_str(&format!("## Slide {num}\n"));
        out.push_str(&slide_text(&xml));
        let notes = format!("ppt/notesSlides/notesSlide{num}.xml");
        if let Ok(mut n) = z.by_name(&notes) {
            let mut nx = String::new();
            if n.read_to_string(&mut nx).is_ok() {
                let t = slide_text(&nx);
                if !t.trim().is_empty() {
                    out.push_str("Notes: ");
                    out.push_str(t.trim());
                    out.push('\n');
                }
            }
        }
        out.push('\n');
    }
    Ok(out)
}

fn slide_text(xml: &str) -> String {
    let mut r = Reader::from_str(xml);
    let mut out = String::new();
    let mut para = String::new();
    let mut in_t = false;
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) if local(e.name().as_ref()) == b"t" => in_t = true,
            Ok(Event::End(e)) => match local(e.name().as_ref()) {
                b"t" => in_t = false,
                b"p" => {
                    if !para.trim().is_empty() {
                        out.push_str(para.trim());
                        out.push('\n');
                    }
                    para.clear();
                }
                _ => {}
            },
            Ok(Event::Text(t)) if in_t => para.push_str(&text_of(&t)),
            Ok(Event::GeneralRef(r)) if in_t => para.push_str(&entity(&r)),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

#[allow(clippy::too_many_arguments)]
fn text_shape(id: u32, name: &str, ph: &str, x: i64, y: i64, w: i64, h: i64, paras: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm></p:spPr><p:txBody><a:bodyPr wrap="square"><a:normAutofit/></a:bodyPr><a:lstStyle/>{paras}</p:txBody></p:sp>"#
    )
}

fn para(text: &str, size: u32, bold: bool, colour: &str, bullet: bool) -> String {
    let b = if bold { r#" b="1""# } else { "" };
    let ppr = if bullet {
        r#"<a:pPr marL="342900" indent="-342900"><a:buFont typeface="Arial"/><a:buChar char="&#8226;"/></a:pPr>"#
    } else {
        r#"<a:pPr><a:buNone/></a:pPr>"#
    };
    format!(
        r#"<a:p>{ppr}<a:r><a:rPr lang="en-US" sz="{size}"{b} dirty="0"><a:solidFill><a:srgbClr val="{colour}"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p>"#,
        esc(text)
    )
}

const THEME: &str = r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="HashGentic"><a:themeElements><a:clrScheme name="HashGentic"><a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1><a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="1F1E1B"/></a:dk2><a:lt2><a:srgbClr val="F4F1EA"/></a:lt2><a:accent1><a:srgbClr val="C9A96E"/></a:accent1><a:accent2><a:srgbClr val="5B7DB1"/></a:accent2><a:accent3><a:srgbClr val="6E9F72"/></a:accent3><a:accent4><a:srgbClr val="B5654F"/></a:accent4><a:accent5><a:srgbClr val="7F6AA6"/></a:accent5><a:accent6><a:srgbClr val="4A9A9E"/></a:accent6><a:hlink><a:srgbClr val="2F5E9E"/></a:hlink><a:folHlink><a:srgbClr val="6B4E8E"/></a:folHlink></a:clrScheme><a:fontScheme name="HashGentic"><a:majorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme><a:fmtScheme name="HashGentic"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="12700"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements><a:objectDefaults/><a:extraClrSchemeLst/></a:theme>"#;

/// A PowerPoint deck from slides of a title, an optional subtitle and bullets.
pub fn write_pptx(spec: &Value) -> Result<(Vec<u8>, String), String> {
    let slides = spec["slides"].as_array().ok_or("slides must be a list")?;
    if slides.is_empty() {
        return Err("a deck needs at least one slide".into());
    }
    let dark = spec["style"].as_str() == Some("dark");
    let (bg, fg, sub, accent) = if dark {
        ("141412", "F3F1EC", "A8A399", "C9A96E")
    } else {
        ("FFFFFF", "1F1E1B", "6B675F", "A07B3C")
    };
    let (cx, cy) = (12_192_000i64, 6_858_000i64);
    let mut parts: Vec<(String, String)> = Vec::new();
    let n = slides.len();

    let mut types = String::from(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/><Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/><Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/><Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/><Override PartName="/docProps/app.xml" ContentType="application/vnd.openxmlformats-officedocument.extended-properties+xml"/>"#,
    );
    for i in 1..=n {
        types.push_str(&format!(r#"<Override PartName="/ppt/slides/slide{i}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>"#));
    }
    types.push_str("</Types>");
    parts.push(("[Content_Types].xml".into(), format!("{HEAD}{types}")));
    parts.push(("_rels/.rels".into(), format!(r#"{HEAD}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties" Target="docProps/app.xml"/></Relationships>"#)));
    let title = esc(spec["title"].as_str().unwrap_or("Presentation"));
    parts.push(("docProps/core.xml".into(), format!(r#"{HEAD}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title>{title}</dc:title></cp:coreProperties>"#)));
    parts.push(("docProps/app.xml".into(), format!(r#"{HEAD}<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>HashGentic</Application><Slides>{n}</Slides></Properties>"#)));

    let mut ids = String::new();
    let mut rels = String::from(
        r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/>"#,
    );
    for i in 1..=n {
        ids.push_str(&format!(r#"<p:sldId id="{}" r:id="rId{}"/>"#, 255 + i, i + 2));
        rels.push_str(&format!(r#"<Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide{i}.xml"/>"#, i + 2));
    }
    parts.push(("ppt/presentation.xml".into(), format!(r#"{HEAD}<p:presentation {NS} saveSubsetFonts="1"><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx="{cx}" cy="{cy}"/><p:notesSz cx="6858000" cy="9144000"/><p:defaultTextStyle><a:defPPr><a:defRPr lang="en-US"/></a:defPPr></p:defaultTextStyle></p:presentation>"#)));
    parts.push(("ppt/_rels/presentation.xml.rels".into(), format!(r#"{HEAD}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#)));

    let tree_head = r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"#;
    parts.push(("ppt/slideMasters/slideMaster1.xml".into(), format!(r#"{HEAD}<p:sldMaster {NS}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="{bg}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree>{tree_head}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr><a:defRPr sz="4000"/></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr><a:defRPr sz="2200"/></a:lvl1pPr></p:bodyStyle><p:otherStyle><a:lvl1pPr><a:defRPr sz="1800"/></a:lvl1pPr></p:otherStyle></p:txStyles></p:sldMaster>"#)));
    parts.push(("ppt/slideMasters/_rels/slideMaster1.xml.rels".into(), format!(r#"{HEAD}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/></Relationships>"#)));
    parts.push(("ppt/slideLayouts/slideLayout1.xml".into(), format!(r#"{HEAD}<p:sldLayout {NS} type="obj" preserve="1"><p:cSld name="Title and Content"><p:spTree>{tree_head}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"#)));
    parts.push(("ppt/slideLayouts/_rels/slideLayout1.xml.rels".into(), format!(r#"{HEAD}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/></Relationships>"#)));
    parts.push(("ppt/theme/theme1.xml".into(), format!("{HEAD}{THEME}")));

    let margin = 685_800i64;
    let mut bullets_total = 0;
    for (i, s) in slides.iter().enumerate() {
        let t = s["title"].as_str().unwrap_or("");
        let subtitle = s["subtitle"].as_str();
        let items: Vec<&str> = s["bullets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        bullets_total += items.len();
        let mut shapes = String::new();
        if items.is_empty() {
            // A title slide: big title in the middle, subtitle under it.
            shapes.push_str(&text_shape(
                2,
                "Title",
                r#"<p:ph type="ctrTitle"/>"#,
                margin,
                cy / 3,
                cx - 2 * margin,
                1_400_000,
                &para(t, 4400, true, fg, false),
            ));
            if let Some(st) = subtitle {
                shapes.push_str(&text_shape(
                    3,
                    "Subtitle",
                    r#"<p:ph type="subTitle" idx="1"/>"#,
                    margin,
                    cy / 3 + 1_500_000,
                    cx - 2 * margin,
                    900_000,
                    &para(st, 2200, false, sub, false),
                ));
            }
        } else {
            shapes.push_str(&text_shape(
                2,
                "Title",
                r#"<p:ph type="title"/>"#,
                margin,
                457_200,
                cx - 2 * margin,
                1_000_000,
                &para(t, 3400, true, fg, false),
            ));
            let mut body: String = items.iter().map(|b| para(b, 2000, false, fg, true)).collect();
            if let Some(st) = subtitle {
                body = para(st, 1800, false, accent, false) + &body;
            }
            shapes.push_str(&text_shape(
                3,
                "Content",
                r#"<p:ph idx="1"/>"#,
                margin,
                1_600_000,
                cx - 2 * margin,
                cy - 2_300_000,
                &body,
            ));
        }
        parts.push((format!("ppt/slides/slide{}.xml", i + 1), format!(r#"{HEAD}<p:sld {NS}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="{bg}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree>{tree_head}{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#)));
        parts.push((format!("ppt/slides/_rels/slide{}.xml.rels", i + 1), format!(r#"{HEAD}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/></Relationships>"#)));
    }

    let mut buf = Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, body) in &parts {
            z.start_file(name.as_str(), opts).map_err(|e| e.to_string())?;
            z.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
        }
        z.finish().map_err(|e| e.to_string())?;
    }
    Ok((
        buf.into_inner(),
        format!("PowerPoint deck: {n} slides, {bullets_total} bullet points"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scratch(name: &str) -> std::path::PathBuf {
        let d = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/office-tests");
        std::fs::create_dir_all(&d).unwrap();
        d.join(name)
    }

    #[tokio::test]
    async fn converts_with_libreoffice_when_installed() {
        if soffice().is_none() {
            return;
        }
        let (bytes, _) =
            write_docx(&json!({ "blocks": [{ "type": "heading", "level": 1, "text": "Converted" }] })).unwrap();
        let p = scratch("convert.docx");
        std::fs::write(&p, bytes).unwrap();
        let (pdf, summary) = convert(&p, "pdf").await.unwrap();
        assert!(pdf.starts_with(b"%PDF"), "{summary}");
        let (odt, _) = convert(&p, "odt").await.unwrap();
        let q = scratch("convert.odt");
        std::fs::write(&q, odt).unwrap();
        assert!(read_any(&q).await.unwrap().contains("Converted"));
    }

    #[test]
    fn numbers_written_as_text_become_numbers() {
        assert_eq!(as_number("1200"), Some(1200.0));
        assert_eq!(as_number("-3.5"), Some(-3.5));
        assert_eq!(as_number("1,250.00"), Some(1250.0));
        assert_eq!(as_number("00123"), None);
        assert_eq!(as_number("0.5"), Some(0.5));
        assert_eq!(as_number("12,34"), None);
        assert_eq!(as_number("2026-12-15"), None);
        assert_eq!(as_number("Rent"), None);
    }

    #[tokio::test]
    async fn a_total_of_numbers_given_as_text_adds_up() {
        if soffice().is_none() {
            return;
        }
        let spec = json!({ "sheets": [{ "name": "Budget", "rows": [["Item", "Cost"], ["Rent", "1200"], ["Food", "400"], ["Travel", "150"], ["Total", "=SUM(B2:B4)"]] }] });
        let (bytes, _) = write_xlsx(&spec).unwrap();
        let p = scratch("budget.xlsx");
        std::fs::write(&p, bytes).unwrap();
        let report = recalculate(&p).await.unwrap();
        assert!(report.contains("Budget!B5 = SUM(B2:B4)  ->  1750"), "{report}");
        assert!(!report.contains("WARNING"), "{report}");
    }

    #[test]
    fn cell_names_go_both_ways() {
        assert_eq!(col_name(0), "A");
        assert_eq!(col_name(25), "Z");
        assert_eq!(col_name(26), "AA");
        assert_eq!(parse_cell("B7"), Some((6, 1)));
        assert_eq!(parse_cell("$AA$10"), Some((9, 26)));
        assert_eq!(parse_cell("7B"), None);
    }

    #[test]
    fn a_workbook_keeps_its_formulas_and_can_be_edited() {
        let spec = json!({ "sheets": [{ "name": "Sales", "rows": [["Month", "Units", "Price", "Total"], ["Jan", 10, 2.5, "=B2*C2"], ["Feb", 12, 2.5, "=B3*C3"], ["Sum", "=SUM(B2:B3)", null, "=SUM(D2:D3)"]], "number_formats": { "D": "#,##0.00" }, "charts": [{ "type": "column", "title": "Units", "series": [{ "values": "Sales!$B$2:$B$3", "categories": "Sales!$A$2:$A$3" }] }] }] });
        let (bytes, summary) = write_xlsx(&spec).unwrap();
        assert!(
            summary.contains("4 formulas") && summary.contains("1 charts"),
            "{summary}"
        );
        let p = scratch("sales.xlsx");
        std::fs::write(&p, &bytes).unwrap();
        let text = read(&p).unwrap();
        assert!(text.contains("A2=Jan"), "{text}");
        assert!(text.contains("D2 = =B2*C2"), "{text}");

        let (edited, _) = edit_xlsx(&p, &json!([{ "sheet": "Sales", "cell": "B2", "value": 20 }, { "sheet": "Sales", "cell": "E1", "value": "=D4/2" }])).unwrap();
        std::fs::write(&p, &edited).unwrap();
        let text = read(&p).unwrap();
        assert!(text.contains("B2=20"), "{text}");
        assert!(text.contains("E1 = =D4/2"), "{text}");
    }

    #[test]
    fn a_word_document_reads_back_its_parts() {
        let spec = json!({ "title": "Report", "blocks": [
            { "type": "heading", "level": 1, "text": "Summary" },
            { "type": "paragraph", "text": "Sales rose **12%** in *March*." },
            { "type": "bullets", "items": ["North", "South"] },
            { "type": "table", "rows": [["Region", "Units"], ["North", 40]] }
        ] });
        let (bytes, _) = write_docx(&spec).unwrap();
        let p = scratch("report.docx");
        std::fs::write(&p, bytes).unwrap();
        let text = read(&p).unwrap();
        assert!(text.contains("# Summary"), "{text}");
        assert!(text.contains("Sales rose 12% in March."), "{text}");
        assert!(text.contains("- North"), "{text}");
        assert!(text.contains("| Region | Units |"), "{text}");
    }

    #[test]
    fn bullets_are_bullets_and_numbered_lists_are_numbers() {
        let spec = json!({ "blocks": [
            { "type": "bullets", "items": ["North"] },
            { "type": "numbered", "items": ["First"] }
        ] });
        let (bytes, _) = write_docx(&spec).unwrap();
        let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut part = |name: &str| {
            let mut s = String::new();
            std::io::Read::read_to_string(&mut z.by_name(name).unwrap(), &mut s).unwrap();
            s.split_whitespace().collect::<String>()
        };
        let numbering = part("word/numbering.xml");
        let doc = part("word/document.xml");
        // The format each list's numId points at, through its abstract list.
        let format_of = |num_id: &str| {
            let num = numbering.split(&format!("<w:numw:numId=\"{num_id}\">")).nth(1).unwrap();
            let abs = num
                .split("w:abstractNumIdw:val=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap();
            let lvl = numbering.split(&format!("w:abstractNumId=\"{abs}\">")).nth(1).unwrap();
            lvl.split("w:numFmtw:val=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap()
                .to_string()
        };
        let ids: Vec<&str> = doc
            .split("<w:numIdw:val=\"")
            .skip(1)
            .map(|r| r.split('"').next().unwrap())
            .collect();
        assert_eq!(ids.len(), 2, "{doc}");
        assert_eq!(format_of(ids[0]), "bullet");
        assert_eq!(format_of(ids[1]), "decimal");
    }

    #[test]
    fn a_deck_reads_back_slide_by_slide() {
        let spec = json!({ "title": "Plan", "slides": [
            { "title": "Quarterly plan", "subtitle": "Q1 2027" },
            { "title": "Goals", "bullets": ["Grow sales", "Hire two people"] }
        ] });
        let (bytes, summary) = write_pptx(&spec).unwrap();
        assert!(summary.contains("2 slides"));
        let p = scratch("plan.pptx");
        std::fs::write(&p, bytes).unwrap();
        let text = read(&p).unwrap();
        assert!(text.contains("## Slide 1\nQuarterly plan\nQ1 2027"), "{text}");
        assert!(
            text.contains("## Slide 2\nGoals\nGrow sales\nHire two people"),
            "{text}"
        );
    }
}
