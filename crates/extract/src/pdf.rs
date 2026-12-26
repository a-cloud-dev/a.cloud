use hayro_interpret::font::GlyphRun;
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::kurbo::{Affine, BezPath, Point, Rect, Vec2};
use hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
    InterpreterCache, InterpreterSettings, SoftMask, interpret_page,
};

use crate::{ExtractError, MAX_TEXT_BYTES};

const SOFT_HYPHEN: char = '\u{ad}';
const UNITS_PER_EM: f64 = 1000.0;
const NEW_LINE: f64 = 0.6;
const JUMP_BACK: f64 = -0.6;
const SPACE: f64 = 0.15;
const SAME_PLACE: f64 = 0.1;
const RAISED: f64 = 0.2;
const SMALLER: f64 = 0.8;
const LONGEST_UNIT: usize = 2;

pub fn text(bytes: Vec<u8>) -> Result<String, ExtractError> {
    let pdf = Pdf::new(bytes).map_err(|error| ExtractError::Unsupported(format!("{error:?}")))?;
    let cache = InterpreterCache::new();
    let mut words = Words::default();
    for page in pdf.pages().iter() {
        let mut context = Context::new(
            Affine::IDENTITY,
            Rect::new(0.0, 0.0, 1.0, 1.0),
            &cache,
            pdf.xref(),
            InterpreterSettings::default(),
        );
        interpret_page(page, &mut context, &mut words);
        words.end_page();
        if words.text.len() > MAX_TEXT_BYTES {
            break;
        }
    }
    Ok(tidy(&words.text))
}

struct Pen {
    start: Point,
    end: Point,
    along: Vec2,
    size: f64,
    text: String,
}

#[derive(Default)]
struct Words {
    text: String,
    last: Option<Pen>,
}

impl Words {
    fn end_page(&mut self) {
        self.last = None;
        self.text.push_str("\n\n");
    }

    fn ends_in_word(&self) -> bool {
        let letters = self
            .text
            .chars()
            .rev()
            .take_while(|one| one.is_alphabetic());
        letters.take(LONGEST_UNIT + 1).count() > LONGEST_UNIT
    }

    fn put(&mut self, pen: Pen) {
        if let Some(last) = &self.last {
            let size = last.size.max(pen.size);
            let is_drawn_twice =
                last.text == pen.text && (pen.start - last.start).hypot() < SAME_PLACE * size;
            if is_drawn_twice {
                return;
            }
            let step = pen.start - last.end;
            let forward = step.dot(last.along) / size;
            let raised = last.along.cross(step) / size;
            let is_note = raised > RAISED && pen.size < SMALLER * last.size && self.ends_in_word();
            if raised.abs() > NEW_LINE || forward < JUMP_BACK {
                self.text.push('\n');
            } else if (forward > SPACE || is_note) && !self.text.ends_with(char::is_whitespace) {
                self.text.push(' ');
            }
        }
        self.text.push_str(&pen.text);
        self.last = Some(pen);
    }
}

fn unicode(found: BfString) -> String {
    let text = match found {
        BfString::Char(one) => one.to_string(),
        BfString::String(several) => several,
    };
    text.chars()
        .map(|one| match one {
            SOFT_HYPHEN => '-',
            _ if one.is_control() => ' ',
            _ => one,
        })
        .collect()
}

impl Device<'_> for Words {
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, '_>, props: DrawProps<'_>, _: &DrawMode) {
        for glyph in run.glyphs() {
            let Some(text) = glyph.as_unicode().map(unicode) else {
                continue;
            };
            let place = props.transform * glyph.transform();
            let start = place * Point::ZERO;
            let across = place * Point::new(UNITS_PER_EM, 0.0) - start;
            let size = (place * Point::new(0.0, UNITS_PER_EM) - start).hypot();
            if !(size.is_finite() && size > 0.0 && across.hypot() > 0.0) {
                continue;
            }
            let width = match &**glyph {
                hayro_interpret::font::Glyph::Outline(outline) => outline.advance_width(),
                hayro_interpret::font::Glyph::Type3(drawn) => drawn.advance_width(),
            };
            let width = f64::from(width.unwrap_or_default()) / UNITS_PER_EM;
            self.put(Pen {
                start,
                end: start + across * width,
                along: across.normalize(),
                size,
                text,
            });
        }
    }

    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'_>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'_>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_image(&mut self, _: Image<'_, '_>, _: ImageDrawProps<'_>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank = 0;
    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            blank += 1;
            if blank == 1 {
                out.push('\n');
            }
            continue;
        }
        blank = 0;
        out.push_str(line);
        out.push('\n');
    }
    for (joined, letters) in [
        ('\u{fb00}', "ff"),
        ('\u{fb01}', "fi"),
        ('\u{fb02}', "fl"),
        ('\u{fb03}', "ffi"),
        ('\u{fb04}', "ffl"),
    ] {
        out = out.replace(joined, letters);
    }
    out
}
