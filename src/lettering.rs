use crate::Screen;
// Five vertical columns per character, top pixel in the low bit.
const CHARS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789<>/";
const FONT: [[u8; 5]; 39] = [
    [126, 9, 9, 9, 126],
    [127, 73, 73, 73, 54],
    [62, 65, 65, 65, 34],
    [127, 65, 65, 34, 28],
    [127, 73, 73, 73, 65],
    [127, 9, 9, 9, 1],
    [62, 65, 73, 73, 122],
    [127, 8, 8, 8, 127],
    [65, 65, 127, 65, 65],
    [32, 64, 65, 63, 1],
    [127, 8, 20, 34, 65],
    [127, 64, 64, 64, 64],
    [127, 2, 12, 2, 127],
    [127, 4, 8, 16, 127],
    [62, 65, 65, 65, 62],
    [127, 9, 9, 9, 6],
    [62, 65, 81, 33, 94],
    [127, 9, 25, 41, 70],
    [38, 73, 73, 73, 50],
    [1, 1, 127, 1, 1],
    [63, 64, 64, 64, 63],
    [31, 32, 64, 32, 31],
    [127, 32, 24, 32, 127],
    [99, 20, 8, 20, 99],
    [7, 8, 112, 8, 7],
    [97, 81, 73, 69, 67],
    [62, 65, 65, 65, 62],
    [0, 66, 127, 64, 0],
    [98, 81, 73, 73, 70],
    [34, 65, 73, 73, 54],
    [24, 20, 18, 127, 16],
    [39, 69, 69, 69, 57],
    [62, 73, 73, 73, 48],
    [1, 1, 113, 9, 7],
    [54, 73, 73, 73, 54],
    [6, 73, 73, 73, 62],
    [8, 28, 54, 99, 65],
    [65, 99, 54, 28, 8],
    [96, 16, 8, 4, 3],
];
fn dots(i: usize, mut f: impl FnMut(i32, i32)) {
    for (x, col) in FONT[i].iter().enumerate() {
        for y in 0..7 {
            if col & (1 << y) != 0 {
                f(x as i32, y)
            }
        }
    }
}
pub fn pack(sheet: &mut [u8]) {
    for i in 0..FONT.len() {
        dots(i, |x, y| {
            for dy in 0..2 {
                let j = ((1900 + y as usize * 2 + dy) * 2048 + 16 * i + x as usize * 2 + 4) * 4;
                sheet[j..j + 12].fill(255)
            }
        });
    }
}
impl Screen {
    pub fn label(&mut self, cx: i32, y: i32, size: i32, text: &str, color: [u8; 3]) {
        let mut x = cx - (6 * text.len() as i32 - 1) * size / 2;
        for ch in text.chars() {
            if let Some(i) = CHARS.find(ch) {
                if self.phone {
                    let u = (16 * i + 4) as f32;
                    self.quad(
                        x,
                        y,
                        5 * size + 1,
                        7 * size,
                        color,
                        1.,
                        0,
                        [u / 2048., 1900. / 2048., (u + 11.) / 2048., 1914. / 2048.],
                    );
                } else {
                    dots(i, |dx, dy| {
                        self.fill(
                            x + dx * size,
                            y + dy * size,
                            size + (size > 1) as i32,
                            size,
                            color,
                            1.,
                        )
                    })
                }
            }
            x += size * 6;
        }
    }
}
/// Bake each heading once at the same pixel scale as the score screen.
pub fn headline(sheet: &mut [u8], left: i32, top: i32, title: &str) {
    let start = 108 - (title.len() as i32 * 26 - 6) / 2;
    for (radius, offset, color) in [
        (5, 5, [84, 56, 71, 90]),
        (4, 3, [84, 56, 71, 255]),
        (4, 0, [84, 56, 71, 255]),
        (2, 0, [255, 250, 242, 255]),
        (0, 0, [252, 120, 88, 255]),
    ] {
        for (n, ch) in title.chars().enumerate() {
            dots(CHARS.find(ch).unwrap(), |x, y| {
                for dy in -radius..4 + radius {
                    for dx in -radius..4 + radius {
                        let px = start + n as i32 * 26 + x * 4 + dx;
                        let py = 9 + y * 4 + dy + offset;
                        let j = (((top + py) * 1024 + left + px) * 4) as usize;
                        let mut ink = color;
                        if radius == 0 && py < 23 {
                            ink = [255, 166, 73, 255];
                        }
                        sheet[j..j + 4].copy_from_slice(&ink);
                    }
                }
            })
        }
    }
}
// Counter some of the color loss on the 3D handset. Keep neutral whites,
// black, transparency and the desktop source sheet unchanged.
pub fn compensate(sheet: &mut [u8]) {
    for px in sheet.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let [r, g, b] = [px[0] as f32, px[1] as f32, px[2] as f32];
        let l = 0.213 * r + 0.715 * g + 0.072 * b;
        for c in &mut px[..3] {
            let v = l + 1.26 * (*c as f32 - l);
            *c = ((v - 128.) * 1.08 + 128.).round().clamp(0., 255.) as u8;
        }
    }
}
