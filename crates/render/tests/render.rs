#![expect(clippy::expect_used)]

use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use acloud_render::{Kind, RenderError, pdf_from_text, render_with};
use flate2::Compression;
use flate2::write::ZlibEncoder;
use image::ImageEncoder;

const RENDERER: &str = env!("CARGO_BIN_EXE_acloud-render");
const GENEROUS: Duration = Duration::from_secs(30);

fn sample(name: &str, bytes: &[u8]) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("acloud-render-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("directory");
    let path = directory.join(name);
    std::fs::write(&path, bytes).expect("sample");

    path
}

async fn render(kind: Kind, path: &std::path::Path) -> (Result<Vec<u8>, RenderError>, Duration) {
    let started = Instant::now();
    let outcome = render_with(std::path::Path::new(RENDERER), kind, path, 256).await;

    (outcome, started.elapsed())
}

fn pdf_with(media_box: &str, extra_objects: &str, content: &str, resources: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox {media_box} /Resources {resources} /Contents 4 0 R >>"
        ),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
    ];
    let mut pdf = b"%PDF-1.4\n".to_vec();
    for (index, object) in objects.iter().enumerate() {
        pdf.extend_from_slice(format!("{} 0 obj\n{object}\nendobj\n", index + 1).as_bytes());
    }
    pdf.extend_from_slice(extra_objects.as_bytes());
    pdf.extend_from_slice(b"trailer\n<< /Size 10 /Root 1 0 R >>\n%%EOF\n");

    pdf
}

#[tokio::test]
async fn a_text_file_becomes_a_thumbnail_with_visible_text() {
    let path = sample(
        "notes.txt",
        b"# Notes\n\nFirst line of the file\nSecond line",
    );

    let (outcome, _) = render(Kind::Text, &path).await;

    let image = image::load_from_memory(&outcome.expect("rendered")).expect("webp");
    assert!(image.width() <= 256 && image.height() <= 256);
    let darkest = image
        .to_rgb8()
        .pixels()
        .map(|pixel| pixel.0[0])
        .min()
        .unwrap_or(255);
    let has_ink = darkest < 200;
    assert!(has_ink, "the page is blank, darkest pixel {darkest}");
}

#[tokio::test]
async fn a_huge_text_file_is_read_only_at_its_head() {
    let path = sample("huge.txt", &vec![b'a'; 20 * 1024 * 1024]);

    let (outcome, elapsed) = render(Kind::Text, &path).await;

    assert!(outcome.is_ok());
    assert!(elapsed < GENEROUS);
}

#[tokio::test]
async fn a_real_pdf_renders_its_first_page() {
    let path = sample(
        "real.pdf",
        &pdf_from_text(b"Quarterly report\nRevenue is up"),
    );

    let (outcome, _) = render(Kind::Pdf, &path).await;

    assert!(image::load_from_memory(&outcome.expect("rendered")).is_ok());
}

fn bomb_pdf() -> Vec<u8> {
    let mut bomb = ZlibEncoder::new(Vec::new(), Compression::fast());
    for _ in 0..256 {
        bomb.write_all(&vec![b' '; 2 * 1024 * 1024])
            .expect("compress");
    }
    let bomb = bomb.finish().expect("finish");
    {
        let mut pdf = pdf_with("[0 0 200 200]", "", "q Q", "<< >>");
        let marker = b"4 0 obj";
        let at = pdf
            .windows(marker.len())
            .position(|window| window == marker)
            .expect("object");
        pdf.truncate(at);
        pdf.extend_from_slice(
            format!(
                "4 0 obj\n<< /Length {} /Filter /FlateDecode >>\nstream\n",
                bomb.len()
            )
            .as_bytes(),
        );
        pdf.extend_from_slice(&bomb);
        pdf.extend_from_slice(b"\nendstream\nendobj\ntrailer\n<< /Size 5 /Root 1 0 R >>\n%%EOF\n");
        pdf
    }
}

#[tokio::test]
async fn broken_and_hostile_pdfs_fail_cleanly_without_hurting_the_caller() {
    let valid = pdf_from_text(b"hello world");
    let bomb_pdf = bomb_pdf();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("truncated.pdf", valid[..valid.len() / 2].to_vec()),
        ("garbage.pdf", (0..10_000_u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 24) as u8).collect()),
        ("empty.pdf", Vec::new()),
        ("huge-page.pdf", pdf_with("[0 0 1000000000 1000000000]", "", "0 0 m 10 10 l S", "<< >>")),
        ("negative-page.pdf", pdf_with("[0 0 -5 -5]", "", "q Q", "<< >>")),
        ("nan-page.pdf", pdf_with("[0 0 nan nan]", "", "q Q", "<< >>")),
        (
            "cyclic-pages.pdf",
            b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [2 0 R] /Count 1 >>\nendobj\ntrailer\n<< /Size 3 /Root 1 0 R >>\n%%EOF\n".to_vec(),
        ),
        (
            "recursive-form.pdf",
            pdf_with(
                "[0 0 200 200]",
                "5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << /XObject << /Fm0 5 0 R >> >> /Length 7 >>\nstream\n/Fm0 Do\nendstream\nendobj\n",
                "/Fm0 Do",
                "<< /XObject << /Fm0 5 0 R >> >>",
            ),
        ),
        ("deep-nesting.pdf", {
            let mut pdf = b"%PDF-1.4\n1 0 obj\n".to_vec();
            pdf.extend(std::iter::repeat_n(b'[', 400_000));
            pdf.extend_from_slice(b"\nendobj\ntrailer\n<< /Size 2 /Root 1 0 R >>\n%%EOF\n");
            pdf
        }),
        ("flate-bomb.pdf", bomb_pdf),
    ];

    for (name, bytes) in cases {
        let path = sample(name, &bytes);
        let (outcome, elapsed) = render(Kind::Pdf, &path).await;

        assert!(elapsed < GENEROUS, "{name} took {elapsed:?}");
        if let Ok(image) = &outcome {
            assert!(
                image::load_from_memory(image).is_ok(),
                "{name} produced a broken image"
            );
        }
        if ["garbage.pdf", "empty.pdf", "huge-page.pdf"].contains(&name) {
            assert!(outcome.is_err(), "{name} should be refused");
        }
    }
    let (after, _) = render(Kind::Pdf, &sample("after.pdf", &valid)).await;
    assert!(
        after.is_ok(),
        "the renderer still works after the hostile files"
    );
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let pixels = vec![200_u8; (width * height * 4) as usize];
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&pixels, width, height, image::ExtendedColorType::Rgba8)
        .expect("a png");
    out
}

#[tokio::test]
async fn a_picture_is_drawn_anew_and_fitted() {
    let path = sample("page.png", &png(600, 300));

    let (outcome, _) = render(Kind::Picture, &path).await;

    let drawn = image::load_from_memory(&outcome.expect("drawn")).expect("an image");
    assert_eq!((drawn.width(), drawn.height()), (256, 128));
}

#[tokio::test]
async fn only_modest_png_and_jpeg_pictures_are_taken() {
    let wide = png(5000, 1);
    let mut heavy = png(10, 10);
    heavy.resize(2 * 1024 * 1024, 0);
    let refused: [(&str, &[u8]); 4] = [
        ("drawing.svg", b"<svg xmlns='http://www.w3.org/2000/svg'/>"),
        ("old.gif", b"GIF89a\x01\x00\x01\x00\x00\x00\x00;"),
        ("wide.png", &wide),
        ("heavy.png", &heavy),
    ];
    for (name, bytes) in refused {
        let (outcome, _) = render(Kind::Picture, &sample(name, bytes)).await;

        assert!(outcome.is_err(), "{name} was drawn");
    }
}
