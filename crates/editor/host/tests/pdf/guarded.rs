use pdfcraft_engine::sign::keys::PrivateKey;
use pdfcraft_engine::sign::pkcs12::DigitalId;
use pdfcraft_engine::sign::x509::{Certificate, Name, Time};
use pdfcraft_engine::{Edit, Protection, Session, SignOptions};
use std::error::Error;
use std::fmt::Write as _;
use std::sync::Arc;

pub type Check = Result<(), Box<dyn Error>>;

const SIGNING_TIME: i64 = 1_800_000_000;

fn assembled(objects: &[String]) -> Vec<u8> {
    let mut pdf = String::from("%PDF-1.7\n");
    let mut table = String::new();
    for (index, object) in objects.iter().enumerate() {
        let _ = writeln!(table, "{:010} 00000 n ", pdf.len());
        let _ = write!(pdf, "{} 0 obj\n{object}\nendobj\n", index + 1);
    }
    let start = pdf.len();
    let size = objects.len() + 1;
    let _ = write!(
        pdf,
        "xref\n0 {size}\n0000000000 65535 f \n{table}trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    );
    pdf.into_bytes()
}

fn stream(entries: &str, body: &str) -> String {
    format!(
        "<< {entries} /Length {} >>\nstream\n{body}\nendstream",
        body.len()
    )
}

fn text_page(height: usize, ops: &str) -> Vec<u8> {
    assembled(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 2000 {height}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>"
        ),
        stream("", ops),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".into(),
    ])
}

pub fn text_line(text: &str) -> Vec<u8> {
    text_page(220, &format!("BT /F1 14 Tf 30 157 Td ({text}) Tj ET"))
}

pub fn rows(count: usize) -> Vec<u8> {
    let height = count * 6 + 20;
    let mut ops = format!("BT /F1 4 Tf 30 {} Td", height - 10);
    for row in 0..count {
        let _ = write!(ops, " (Row {row}) Tj 0 -6 Td");
    }
    ops.push_str(" ET");
    text_page(height, &ops)
}

pub fn scans(pages: usize, side: usize) -> Vec<u8> {
    let kids: String = (0..pages)
        .map(|page| format!("{} 0 R ", page + 5))
        .collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>"),
        stream("", &format!("q {side} 0 0 {side} 0 0 cm /Scan Do Q")),
        stream(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8",
            "x",
        ),
    ];
    objects.extend((0..pages).map(|_| {
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {side} {side}] /Contents 3 0 R /Resources << /XObject << /Scan 4 0 R >> >> >>")
    }));
    assembled(&objects)
}

pub fn padded(pdf: &[u8], bytes: usize) -> Vec<u8> {
    let mut padded = pdf.to_vec();
    let end = padded.len();
    padded.extend(std::iter::repeat_n(b' ', bytes));
    padded.extend_from_slice(b"\n");
    padded.extend_from_slice(&pdf[end - trailer_length(pdf)..]);
    padded
}

fn trailer_length(pdf: &[u8]) -> usize {
    let marker = b"startxref";
    pdf.windows(marker.len())
        .rposition(|window| window == marker)
        .map_or(0, |at| pdf.len() - at)
}

pub fn signed(pdf: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let key = PrivateKey::generate_p256()?;
    let name = Name::build("Synthetic signer", "", "", "", "");
    let from = Time {
        year: 2026,
        month: 1,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
    };
    let certificate = Certificate::self_signed(&name, &key, from, 5, &[1])?;
    let id = DigitalId {
        key,
        certificate,
        chain: Vec::new(),
        friendly_name: None,
    };
    let mut session = Session::new().with_clock(|| SIGNING_TIME);
    let doc = session.open_new("unsigned.pdf", Arc::new(pdf.to_vec()))?;
    let bytes = session.sign(doc, &id, SignOptions::default())?;
    Ok(bytes.as_ref().clone())
}

pub fn protected(pdf: &[u8], protection: Protection) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut session = Session::new();
    let doc = session.open_new("open.pdf", Arc::new(pdf.to_vec()))?;
    session.apply(doc, Edit::Protect(protection))?;
    Ok(session.save_bytes(doc)?.as_ref().clone())
}
