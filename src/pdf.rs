//! PDF files: reading their text, and making new ones from a styled page.
//!
//! A new PDF is written as HTML with CSS (headings, paragraphs, lists,
//! tables, colours, page sizes) and laid out into pages here, with the fonts
//! installed on the computer, so the model writes something it knows well.

use std::collections::BTreeMap;
use std::path::Path;

/// The text of a PDF, page breaks kept as blank lines.
pub fn read(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let text = match pdf_extract::extract_text_from_mem(&bytes) {
        Ok(t) if !t.trim().is_empty() => t,
        _ => {
            // A second reader, when the computer has one.
            let out = std::process::Command::new("pdftotext")
                .args(["-layout", &path.to_string_lossy(), "-"])
                .stdin(std::process::Stdio::null())
                .output();
            match out {
                Ok(o) if o.status.success() && !o.stdout.is_empty() => String::from_utf8_lossy(&o.stdout).to_string(),
                _ => {
                    return Err(
                        "no text could be read from this PDF: it may be scanned pictures. view_image can look at a picture of a page."
                            .into(),
                    )
                }
            }
        }
    };
    // Collapse long runs of blank lines.
    let mut out = String::new();
    let mut blank = 0;
    for l in text.lines() {
        if l.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(l.trim_end());
        out.push('\n');
    }
    Ok(out)
}

/// A PDF made from an HTML page. `size` is "a4", "letter" or "a4-landscape".
pub fn from_html(html: &str, size: &str) -> Result<(Vec<u8>, String), String> {
    let (w, h) = match size {
        "letter" => (215.9, 279.4),
        "a4-landscape" => (297.0, 210.0),
        "letter-landscape" => (279.4, 215.9),
        _ => (210.0, 297.0),
    };
    let options = printpdf::GeneratePdfOptions {
        page_width: Some(w),
        page_height: Some(h),
        margin_top: Some(16.0),
        margin_bottom: Some(16.0),
        margin_left: Some(16.0),
        margin_right: Some(16.0),
        ..Default::default()
    };
    let mut warnings = Vec::new();
    let doc = printpdf::PdfDocument::from_html(html, &BTreeMap::new(), &BTreeMap::new(), &options, &mut warnings)
        .map_err(|e| format!("the page could not be laid out: {e}"))?;
    let pages = doc.pages.len();
    let mut save_warnings = Vec::new();
    let bytes = doc.save(&printpdf::PdfSaveOptions::default(), &mut save_warnings);
    Ok((bytes, format!("PDF: {pages} pages")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_becomes_a_pdf_that_reads_back() {
        let html = "<html><body><h1>Quarterly report</h1><p>Sales rose in March.</p><ul><li>North</li><li>South</li></ul></body></html>";
        let (bytes, summary) = from_html(html, "a4").unwrap();
        assert!(summary.starts_with("PDF: "), "{summary}");
        assert!(bytes.starts_with(b"%PDF"));
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/pdf-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("report.pdf");
        std::fs::write(&p, bytes).unwrap();
        let text = read(&p).unwrap();
        assert!(text.contains("Quarterly report"), "{text}");
        assert!(text.contains("Sales rose in March."), "{text}");
    }
}
