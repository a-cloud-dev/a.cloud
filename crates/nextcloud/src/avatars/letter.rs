use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder, Rgb, RgbImage};

const GLYPHS: [(char, [&str; 7]); 36] = [
    (
        'A',
        [
            "01110", "10001", "10001", "11111", "10001", "10001", "10001",
        ],
    ),
    (
        'B',
        [
            "11110", "10001", "10001", "11110", "10001", "10001", "11110",
        ],
    ),
    (
        'C',
        [
            "01110", "10001", "10000", "10000", "10000", "10001", "01110",
        ],
    ),
    (
        'D',
        [
            "11110", "10001", "10001", "10001", "10001", "10001", "11110",
        ],
    ),
    (
        'E',
        [
            "11111", "10000", "10000", "11110", "10000", "10000", "11111",
        ],
    ),
    (
        'F',
        [
            "11111", "10000", "10000", "11110", "10000", "10000", "10000",
        ],
    ),
    (
        'G',
        [
            "01110", "10001", "10000", "10111", "10001", "10001", "01111",
        ],
    ),
    (
        'H',
        [
            "10001", "10001", "10001", "11111", "10001", "10001", "10001",
        ],
    ),
    (
        'I',
        [
            "01110", "00100", "00100", "00100", "00100", "00100", "01110",
        ],
    ),
    (
        'J',
        [
            "00111", "00010", "00010", "00010", "00010", "10010", "01100",
        ],
    ),
    (
        'K',
        [
            "10001", "10010", "10100", "11000", "10100", "10010", "10001",
        ],
    ),
    (
        'L',
        [
            "10000", "10000", "10000", "10000", "10000", "10000", "11111",
        ],
    ),
    (
        'M',
        [
            "10001", "11011", "10101", "10101", "10001", "10001", "10001",
        ],
    ),
    (
        'N',
        [
            "10001", "11001", "10101", "10011", "10001", "10001", "10001",
        ],
    ),
    (
        'O',
        [
            "01110", "10001", "10001", "10001", "10001", "10001", "01110",
        ],
    ),
    (
        'P',
        [
            "11110", "10001", "10001", "11110", "10000", "10000", "10000",
        ],
    ),
    (
        'Q',
        [
            "01110", "10001", "10001", "10001", "10101", "10010", "01101",
        ],
    ),
    (
        'R',
        [
            "11110", "10001", "10001", "11110", "10100", "10010", "10001",
        ],
    ),
    (
        'S',
        [
            "01111", "10000", "10000", "01110", "00001", "00001", "11110",
        ],
    ),
    (
        'T',
        [
            "11111", "00100", "00100", "00100", "00100", "00100", "00100",
        ],
    ),
    (
        'U',
        [
            "10001", "10001", "10001", "10001", "10001", "10001", "01110",
        ],
    ),
    (
        'V',
        [
            "10001", "10001", "10001", "10001", "10001", "01010", "00100",
        ],
    ),
    (
        'W',
        [
            "10001", "10001", "10001", "10101", "10101", "10101", "01010",
        ],
    ),
    (
        'X',
        [
            "10001", "10001", "01010", "00100", "01010", "10001", "10001",
        ],
    ),
    (
        'Y',
        [
            "10001", "10001", "01010", "00100", "00100", "00100", "00100",
        ],
    ),
    (
        'Z',
        [
            "11111", "00001", "00010", "00100", "01000", "10000", "11111",
        ],
    ),
    (
        '0',
        [
            "01110", "10001", "10011", "10101", "11001", "10001", "01110",
        ],
    ),
    (
        '1',
        [
            "00100", "01100", "00100", "00100", "00100", "00100", "01110",
        ],
    ),
    (
        '2',
        [
            "01110", "10001", "00001", "00010", "00100", "01000", "11111",
        ],
    ),
    (
        '3',
        [
            "11110", "00001", "00001", "01110", "00001", "00001", "11110",
        ],
    ),
    (
        '4',
        [
            "00010", "00110", "01010", "10010", "11111", "00010", "00010",
        ],
    ),
    (
        '5',
        [
            "11111", "10000", "11110", "00001", "00001", "10001", "01110",
        ],
    ),
    (
        '6',
        [
            "00110", "01000", "10000", "11110", "10001", "10001", "01110",
        ],
    ),
    (
        '7',
        [
            "11111", "00001", "00010", "00100", "01000", "01000", "01000",
        ],
    ),
    (
        '8',
        [
            "01110", "10001", "10001", "01110", "10001", "10001", "01110",
        ],
    ),
    (
        '9',
        [
            "01110", "10001", "10001", "01111", "00001", "00010", "01100",
        ],
    ),
];
const PALETTE: [[u8; 3]; 8] = [
    [0, 130, 201],
    [0, 150, 136],
    [96, 125, 139],
    [156, 39, 176],
    [229, 57, 53],
    [245, 124, 0],
    [67, 160, 71],
    [94, 53, 177],
];
const GLYPH_WIDTH: u32 = 5;
const GLYPH_HEIGHT: u32 = 7;
const SIZES: [u32; 6] = [32, 64, 96, 128, 256, MAX_SIZE];
pub const MAX_SIZE: u32 = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Look {
    initial: char,
    palette: usize,
    size: u32,
}

impl Look {
    pub fn of(name: &str, size: u32) -> Self {
        let initial = name
            .chars()
            .find(char::is_ascii_alphanumeric)
            .map_or('?', |letter| letter.to_ascii_uppercase());
        let seed = name.bytes().fold(0_usize, |sum, byte| {
            sum.wrapping_mul(31).wrapping_add(usize::from(byte))
        });

        Self {
            initial,
            palette: seed % PALETTE.len(),
            size: SIZES
                .into_iter()
                .find(|one| *one >= size)
                .unwrap_or(MAX_SIZE),
        }
    }
}

pub fn png(look: Look) -> Vec<u8> {
    let size = look.size;
    let mut canvas = RgbImage::from_pixel(size, size, Rgb(PALETTE[look.palette]));
    if let Some((_, rows)) = GLYPHS.iter().find(|(letter, _)| *letter == look.initial) {
        draw(&mut canvas, rows, size);
    }
    let mut out = Vec::new();
    let _ =
        PngEncoder::new(&mut out).write_image(canvas.as_raw(), size, size, ExtendedColorType::Rgb8);

    out
}

fn draw(canvas: &mut RgbImage, rows: &[&str; 7], size: u32) {
    let scale = (size / 2 / GLYPH_HEIGHT).max(1);
    let left = (size - GLYPH_WIDTH * scale) / 2;
    let top = (size - GLYPH_HEIGHT * scale) / 2;
    for (row, bits) in (0_u32..).zip(rows) {
        for (column, bit) in (0_u32..).zip(bits.chars()) {
            if bit != '1' {
                continue;
            }
            for dy in 0..scale {
                for dx in 0..scale {
                    canvas.put_pixel(
                        left + column * scale + dx,
                        top + row * scale + dy,
                        Rgb([255, 255, 255]),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{Look, MAX_SIZE, SIZES, png};

    #[test]
    fn renders_a_png_of_the_requested_size() {
        let png = png(Look::of("alice", 64));

        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let decoded = image::load_from_memory(&png).expect("decode");
        assert_eq!((decoded.width(), decoded.height()), (64, 64));
    }

    #[test]
    fn huge_sizes_are_capped_to_one_look() {
        assert_eq!(Look::of("alice", 2048), Look::of("alice", 100_000));
        let decoded = image::load_from_memory(&png(Look::of("alice", 2048))).expect("decode");

        assert_eq!(decoded.width(), MAX_SIZE);
    }

    #[test]
    fn a_name_has_only_a_few_looks_however_many_sizes_are_asked_for() {
        let looks: HashSet<Look> = (0..2_000).map(|size| Look::of("alice", size)).collect();

        assert_eq!(looks.len(), SIZES.len());
    }
}
