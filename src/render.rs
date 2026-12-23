use crate::game::Game;
use std::collections::HashMap;
pub fn decode(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut d = png::Decoder::new(bytes);
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = d.read_info().unwrap();
    let mut data = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut data).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    (info.width, info.height, data)
}
// Normalized coordinates on the phone movie. Color is straight RGBA.
#[repr(C)]
pub struct Quad {
    pub xywh: [f32; 4],
    pub angle: f32,
    pub uv: [f32; 4],
    pub color: [u8; 4],
}
pub struct Screen {
    pub tint: Option<[u8; 3]>,
    pub phone: bool,
    pub quads: Vec<Quad>,
    pub pixels: Vec<u8>,
    pub atlas: Vec<u8>,
    rects: HashMap<&'static str, [i32; 4]>,
    pub record: bool,
    pub log: String,
}
fn eased(i: i32, n: i32, p: i32) -> f32 {
    let t = ((i.clamp(0, n) as f32 * (1. / n as f32)) * 100.) as i32;
    let d = t as f64 / 100. - 1.;
    (1. + if p == 5 { d * d * d * d * d } else { d * d * d }) as f32
}
impl Screen {
    pub fn new() -> Self {
        let mut rects = HashMap::new();
        for line in std::str::from_utf8(crate::resource(102))
            .unwrap()
            .lines()
            .filter(|l| !l.is_empty())
        {
            let mut parts = line.split_whitespace();
            let key = parts.next().unwrap();
            let a: Vec<f32> = parts.map(|s| s.parse().unwrap()).collect();
            rects.insert(
                key,
                [
                    (a[2] * 1024.).round() as i32,
                    (a[3] * 1024.).round() as i32,
                    a[0] as i32,
                    a[1] as i32,
                ],
            );
        }
        let mut atlas = decode(crate::resource(101)).2;
        let [left, top, _, _] = rects["button_score"];
        let pixel = |x: i32, y: i32| ((y * 1024 + x) * 4) as usize;
        // Only replace the podium ink. Sample each scanline from the
        // original face so the light/dark split passes through the gear.
        for y in 12..46 {
            let clean = pixel(left + 16, top + y);
            for x in 28..90 {
                let i = pixel(left + x, top + y);
                atlas.copy_within(clean..clean + 4, i);
            }
        }
        let gear = [
            "......####......",
            "..##..####..##..",
            ".##############.",
            ".##############.",
            "..############..",
            "..####....####..",
            "#####......#####",
            "#####......#####",
            "#####......#####",
            "#####......#####",
            "..####....####..",
            "..############..",
            ".##############.",
            ".##############.",
            "..##..####..##..",
            "......####......",
        ];
        for (y, row) in gear.iter().enumerate() {
            for (x, c) in row.bytes().enumerate() {
                if c == b'#' {
                    for dy in 0..2 {
                        let i = pixel(left + 42 + x as i32 * 2, top + 14 + y as i32 * 2 + dy);
                        atlas[i..i + 8].copy_from_slice(&[252, 120, 88, 255, 252, 120, 88, 255]);
                    }
                }
            }
        }
        let [u, v, w, h] = rects["button_rate"];
        // Extend only the blank middle of the APK score card. Keep the
        // bevel, rounded corners, drop shadow and the original side pixels.
        let [sx, sy, sw, sh] = rects["score_panel"];
        rects.insert("settings_card", [698, 306, sw, 326]);
        for y in 0..326 {
            let row = if y < 18 {
                y
            } else if y >= 304 {
                sh - 326 + y
            } else {
                14 + y % 2
            };
            let from = pixel(sx, sy + row);
            let to = pixel(698, 306 + y);
            atlas.copy_within(from..from + sw as usize * 4, to);
        }
        for (name, width, v0) in [("selection", 218, 820), ("done", 100, 874)] {
            rects.insert(name, [698, v0, width, h]);
            for y in 0..h {
                for x in 0..width {
                    let col = if x < 20 {
                        x
                    } else if x >= width - 20 {
                        w - width + x
                    } else {
                        18 + x % 2
                    };
                    let from = pixel(u + col, v + y);
                    let to = pixel(698 + x, v0 + y);
                    atlas.copy_within(from..from + 4, to);
                }
            }
        }
        for (i, name) in ["SETTINGS", "KEYBOARD", "GAMEPAD"].into_iter().enumerate() {
            let y = 642 + i as i32 * 56;
            rects.insert(name, [698, y, 216, 52]);
            crate::lettering::headline(&mut atlas, 698, y, name);
        }
        rects.insert("BIRD", [698, 928, 216, 52]);
        crate::lettering::headline(&mut atlas, 698, 928, "BIRD");
        Self {
            tint: None,
            phone: false,
            quads: Vec::with_capacity(72),
            pixels: vec![0; 288 * 512 * 4],
            atlas,
            rects,
            record: false,
            log: String::new(),
        }
    }
    // The original atlas occupies the top left. Each other quadrant holds
    // one bird color, with all three wing frames at every integer tilt.
    fn tile(color: i32, frame: i32, angle: i32) -> (i32, i32) {
        let index = frame * 111 + angle + 20;
        let quadrant = color + 1;
        (
            (quadrant % 2) * 1024 + (index % 21) * 48,
            (quadrant / 2) * 1024 + (index / 21) * 48,
        )
    }
    // 333 masks in the free bands below the pre-rotated sprites.
    // Leave the bottom-left lettering strip (y=1900) untouched.
    fn mask(frame: i32, angle: i32) -> (i32, i32) {
        let n = frame * 111 + angle + 20;
        let (x, y, i) = if n < 150 {
            (1024, 768, n)
        } else if n < 300 {
            (1024, 1792, n - 150)
        } else {
            (0, 1792, n - 300)
        };
        (x + i % 25 * 40, y + i / 25 * 40)
    }
    fn feather(c: &[u8]) -> Option<u8> {
        match c {
            [250, 215, 140, 255] => Some(255),
            [248, 183, 51, 255] => Some(231),
            [224, 128, 44, 255] => Some(177),
            _ => None,
        }
    }
    pub fn prepare_phone_atlas(&mut self) -> *const u8 {
        if self.atlas.len() == 2048 * 2048 * 4 {
            return self.atlas.as_ptr();
        }
        let mut sheet = vec![0u8; 2048 * 2048 * 4];
        for (row, src) in self.atlas.chunks_exact(4096).enumerate() {
            sheet[row * 8192..row * 8192 + 4096].copy_from_slice(src);
        }
        for color in 0..3 {
            for frame in 0..3 {
                let [u, v, _, _] = self.rects[format!("bird{color}_{frame}").as_str()];
                for angle in -20..=90i32 {
                    let (left, top) = Self::tile(color, frame, angle);
                    let (sin, cos) = (angle.rem_euclid(360) as f32 * 3.1415925 / 180.).sin_cos();
                    for y in 0..48 {
                        for x in 0..48 {
                            let dx = x as f32 - 23.5;
                            let dy = y as f32 - 23.5;
                            let a = (24. + dx * cos + dy * sin).floor() as i32;
                            let b = (24. - dx * sin + dy * cos).floor() as i32;
                            if !(0..48).contains(&a) || !(0..48).contains(&b) {
                                continue;
                            }
                            let src = (((v + b) * 1024 + u + a) * 4) as usize;
                            let dst = (((top + y) * 2048 + left + x) * 4) as usize;
                            let c = &self.atlas[src..src + 4];
                            sheet[dst..dst + 4].copy_from_slice(c);
                            if color == 0 {
                                if let Some(l) = Self::feather(c) {
                                    assert!((4..44).contains(&x) && (4..44).contains(&y));
                                    let (mx, my) = Self::mask(frame, angle);
                                    let i = (((my + y - 4) * 2048 + mx + x - 4) * 4) as usize;
                                    sheet[i..i + 4].copy_from_slice(&[l, l, l, 255]);
                                }
                            }
                        }
                    }
                }
            }
        }
        crate::lettering::pack(&mut sheet);
        self.atlas = sheet;
        self.atlas.as_ptr()
    }
    pub(crate) fn sprite(&mut self, key: &str, x: i32, y: i32) {
        self.blit(key, x, y, 1., 0)
    }
    fn blit(&mut self, key: &str, x: i32, y: i32, alpha: f32, angle: i32) {
        if alpha <= 0. {
            return;
        }
        let tint = self.tint.filter(|_| key.starts_with("bird0_"));
        let [u, v, w, h] = self.rects[key];
        let full = key == "white" || key == "black";
        if self.record {
            use std::fmt::Write;
            let (dw, dh) = if full { (864, 1536) } else { (w, h) };
            write!(
                self.log,
                "{key},{x},{y},{dw},{dh},{},{angle};",
                alpha.to_bits()
            )
            .unwrap();
            return;
        }
        if full {
            self.fill(
                0,
                0,
                288,
                512,
                if key == "white" { [255; 3] } else { [0; 3] },
                alpha,
            );
            return;
        }
        if self.phone {
            if x + w > 0 && y + h > 0 && x < 288 && y < 512 {
                // Never rotate in the handset's normalized coordinate system.
                let (u, v) = if key.starts_with("bird") {
                    let k = key.as_bytes();
                    Self::tile((k[4] - b'0') as i32, (k[6] - b'0') as i32, angle)
                } else {
                    (u, v)
                };
                // Clamp the texture interior by half a texel to avoid adjacent pixels.
                self.quad(
                    x,
                    y,
                    w,
                    h,
                    [255, 255, 255],
                    alpha,
                    0,
                    [
                        (u as f32 + 0.5) / 2048.,
                        (v as f32 + 0.5) / 2048.,
                        ((u + w) as f32 - 0.5) / 2048.,
                        ((v + h) as f32 - 0.5) / 2048.,
                    ],
                );
                if let Some(rgb) = tint {
                    let (mx, my) = Self::mask((key.as_bytes()[6] - b'0') as i32, angle);
                    let uv = |v: i32| (v as f32 + 0.5) / 2048.;
                    self.quad(
                        x + 4,
                        y + 4,
                        40,
                        40,
                        rgb,
                        alpha,
                        0,
                        [uv(mx), uv(my), uv(mx + 39), uv(my + 39)],
                    );
                }
            }
            return;
        }
        let (sin, cos) = (angle.rem_euclid(360) as f32 * 3.1415925 / 180.).sin_cos();
        let extra = if angle == 0 { 0 } else { 11 };
        for yy in (y - extra).max(0)..(y + h + extra).min(512) {
            let lo = (x - extra).max(0);
            let hi = (x + w + extra).min(288);
            if h == 512 && w == 288 && x == 0 && y == 0 {
                let i = (yy * 1152) as usize;
                let j = ((v + yy) * 4096 + u * 4) as usize;
                self.pixels[i..i + 1152].copy_from_slice(&self.atlas[j..j + 1152]);
                continue;
            }
            for xx in lo..hi {
                let (mut a, mut b) = (xx - x, yy - y);
                if angle != 0 {
                    let dx = a as f32 - 23.5;
                    let dy = b as f32 - 23.5;
                    a = (24. + dx * cos + dy * sin).floor() as i32;
                    b = (24. - dx * sin + dy * cos).floor() as i32;
                    if a < 0 || b < 0 || a >= w || b >= h {
                        continue;
                    }
                }
                let j = ((v + b) * 4096 + (u + a) * 4) as usize;
                let c = &self.atlas[j..j + 4];
                let mut colored = [255; 4];
                let c = if let Some((rgb, l)) = tint.and_then(|t| Self::feather(c).map(|l| (t, l)))
                {
                    colored[..3].copy_from_slice(&rgb.map(|v| (v as u16 * l as u16 / 255) as u8));
                    &colored[..]
                } else {
                    c
                };
                let i = (yy * 1152 + xx * 4) as usize;
                blend(
                    &mut self.pixels[i..i + 4],
                    c,
                    (c[3] as f32 * alpha).round() as u32,
                );
            }
        }
    }
    pub(crate) fn quad(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        c: [u8; 3],
        alpha: f32,
        angle: i32,
        uv: [f32; 4],
    ) {
        self.quads.push(Quad {
            xywh: [
                (x as f32 + w as f32 * 0.5) / 288.,
                (y as f32 + h as f32 * 0.5) / 512.,
                w as f32 / 288.,
                h as f32 / 512.,
            ],
            angle: (angle as f32).to_radians(),
            uv,
            color: [c[0], c[1], c[2], (255. * alpha).round() as u8],
        })
    }
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3], alpha: f32) {
        if self.phone {
            self.quad(
                x,
                y,
                w,
                h,
                c,
                alpha,
                0,
                [598. / 2048., 462. / 2048., 602. / 2048., 466. / 2048.],
            );
            return;
        }
        for yy in y..y + h {
            for xx in x..x + w {
                let i = ((yy * 288 + xx) * 4) as usize;
                blend(&mut self.pixels[i..i + 4], &c, (alpha * 255.) as u32)
            }
        }
    }
    pub fn digits(&mut self, value: i32, right: i32, y: i32) {
        for (i, d) in value.to_string().chars().rev().enumerate() {
            self.sprite(
                &format!("number_score_0{d}"),
                right - 16 * (1 + i as i32),
                y,
            )
        }
    }
    pub fn draw(&mut self, g: &Game) {
        self.log.clear();
        self.quads.clear();
        self.sprite(if g.day { "bg_day" } else { "bg_night" }, 0, 0);
        if g.title {
            self.sprite("title", 55, 150)
        } else {
            if !g.warm {
                for i in 0..3 {
                    let x = g.x[i];
                    let b = g.bottom[i];
                    if i < 2 || x < 288 {
                        self.sprite("pipe_up", x, b);
                        self.sprite("pipe_down", x, b - 416)
                    }
                }
            }
            if g.dead >= 35 {
                self.blit(
                    "text_game_over",
                    42,
                    130 + g.bounce,
                    eased(g.dead - 34, 60, 5),
                    0,
                )
            } else {
                let s = g.score.to_string();
                let mut x = 143 - s.bytes().map(|d| if d == 49 { 6 } else { 10 }).sum::<i32>();
                for d in s.bytes() {
                    self.sprite(&format!("font_{d:03}"), x, 78);
                    x += if d == 49 { 12 } else { 20 }
                }
            }
        }
        let bob = if g.flight == 0 {
            ((((g.idle % 45) * 8) as f32 * 3.1415925 / 180.).sin() * 4.) as i32
        } else {
            0
        };
        let (x, y) = if g.title { (120, 204) } else { (66, g.y - 14) };
        self.blit(
            &format!(
                "bird{}_{}",
                if self.tint.is_some() {
                    0
                } else {
                    g.color.max(0)
                },
                g.frame()
            ),
            x,
            y + bob,
            1.,
            g.angle as i32,
        );
        self.sprite("land", g.land, 400);
        if g.title {
            self.sprite("brand_copyright", 81, 418)
        } else {
            let a = if g.flight == 0 {
                g.idle.min(30) as f32 * (1. / 30.)
            } else {
                1. - (g.flight - 1).min(30) as f32 * (1. / 30.)
            };
            self.blit("text_ready", 46, 146, a, 0);
            self.blit("tutorial", 87, 220, a, 0);
        }
        if g.title || g.dead >= g.finished() {
            self.sprite("button_play", 20, if g.pressed { 342 } else { 340 });
            self.sprite("button_score", 152, 340);
            if g.title && self.record {
                self.sprite("button_rate", 107, 270);
            }
        }
        if g.dead >= 94 && g.fade != 29 {
            let y = (504. - 311. * eased(g.dead - 93, 30, 5)) as i32;
            self.sprite("score_panel", 25, y);
            self.digits(
                (g.score as f32 * ((g.dead - 123).clamp(0, 30) as f32 * (1. / 30.))) as i32,
                235,
                y + 36,
            );
            self.digits(g.best, 235, y + 78);
            if g.dead >= 153 {
                if g.score > g.old {
                    self.sprite("new", 167, y + 60)
                }
                if g.score >= 10 {
                    self.sprite(&format!("medals_{}", (4 - g.score / 10).max(0)), 57, y + 44);
                    if g.dead >= 183 {
                        self.sprite(
                            &format!(
                                "blink_0{}",
                                [0, 1, 2, 1, 0][(((g.dead - 183) % 30 + 1) / 7) as usize]
                            ),
                            50 + g.spark[0],
                            y + 37 + g.spark[1],
                        )
                    }
                }
            }
        }
        if g.fade == 29 {
            self.blit("black", -144, -256, 1. - eased(1, 30, 3), 0)
        } else if g.fade > 0 {
            self.blit("black", -144, -256, eased(g.fade + 1, 30, 3), 0)
        } else if g.flight == 0 && g.idle < 29 {
            self.blit("black", -144, -256, 1. - eased(g.idle + 1, 30, 3), 0)
        }
        if g.dead > 0 {
            self.blit("white", -144, -256, 1. - eased(g.dead + 1, 60, 5), 0)
        }
    }
}
fn blend(dest: &mut [u8], src: &[u8], a: u32) {
    if a == 0 {
        return;
    }
    if a == 255 {
        dest[..3].copy_from_slice(&src[..3]);
        dest[3] = 255;
        return;
    }
    for k in 0..3 {
        dest[k] = ((src[k] as u32 * a + dest[k] as u32 * (255 - a) + 127) / 255) as u8
    }
    dest[3] = 255;
}
