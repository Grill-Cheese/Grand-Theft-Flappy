use crate::App;
const PS: [&str; 6] = ["SQUARE", "R1", "L1", "TRI", "CROSS", "TOUCH"];
const PADS: [&str; 5] = ["X", "RB", "LB", "Y", "A"];
const CHOICES: &[u8] = b" BCEFGHIJKLMNOPQRTUVXYZ0123456789";
const INK: [u8; 3] = [83, 56, 71];
const GREEN: [u8; 3] = [0, 158, 65];
const ORANGE: [u8; 3] = [210, 82, 27];
const MODES: [&str; 3] = ["RANDOM", "CUSTOM", "RAINBOW"];
const STYLES: [&str; 3] = ["FADE", "PULSE", "FLASH"];
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Main,
    Keyboard,
    Gamepad,
    Bird,
}
#[derive(Clone, Copy)]
pub(crate) struct Options {
    key: u8,
    pad: u8,
    ps_pad: u8,
    pub brightness: u8,
    mode: u8,
    hue: u8,
    style: u8,
    page: Page,
    row: usize,
    focus: bool,
    capture: bool,
    armed: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            key: 32,
            pad: 0,
            ps_pad: 4,
            brightness: 100,
            mode: 0,
            hue: 0,
            style: 0,
            page: Page::Main,
            row: 0,
            focus: false,
            capture: false,
            armed: false,
        }
    }
}
fn hue(t: f32) -> [u8; 3] {
    let h = t.rem_euclid(1.) * 6.;
    let up = (48. + 207. * h.fract()) as u8;
    let down = 255 - (up - 48);
    match h as i32 {
        0 => [255, up, 48],
        1 => [down, 255, 48],
        2 => [48, 255, up],
        3 => [48, down, 255],
        4 => [up, 48, 255],
        _ => [255, 48, down],
    }
}
fn cycle(v: u8, dir: i32, n: i32) -> u8 {
    (v as i32 + dir).rem_euclid(n) as u8
}
impl Options {
    pub fn tint(&self, t: f32) -> Option<[u8; 3]> {
        match self.mode {
            0 => None,
            1 => Some(hue(self.hue as f32 / 24.)),
            _ => Some(match self.style {
                1 => hue(t / 6.)
                    .map(|v| (v as f32 * (0.78 + 0.22 * (t * std::f32::consts::TAU).cos())) as u8),
                2 => hue((t * 2.).floor() / 6.),
                _ => hue(t / 6.),
            }),
        }
    }
    pub fn changed(&self, prev: Self) -> bool {
        self.key != prev.key
            || self.pad != prev.pad
            || self.ps_pad != prev.ps_pad
            || self.capture != prev.capture
    }
    pub fn load(path: &std::path::Path) -> Self {
        let mut o = Self::default();
        let Ok(data) = std::fs::read_to_string(path) else {
            return o;
        };
        let Ok(v) = data
            .split_whitespace()
            .map(str::parse::<u8>)
            .collect::<Result<Vec<_>, _>>()
        else {
            return o;
        };
        let format = match v.as_slice() {
            &[13, k, p, b, m, h, s, ps] if ps < 6 => {
                o.ps_pad = ps;
                vec![12, k, p, b, m, h, s]
            }
            _ => v,
        };
        let (key, pad) = match format.as_slice() {
            &[12, k, p, b, m, h, s] if (30..=100).contains(&b) && m < 3 && h < 24 && s < 3 => {
                o.brightness = b;
                o.mode = m;
                o.hue = h;
                o.style = s;
                (k, p)
            }
            &[_, k, _, p, _] | &[_, k, _, _, _, p, _, _, _] => (k, p),
            _ => return o,
        };
        if CHOICES.contains(&key) {
            o.key = key
        }
        if pad < 5 {
            o.pad = pad
        }
        o
    }
    fn save(&self, path: &std::path::Path) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let data = format!(
            "13 {} {} {} {} {} {} {}",
            self.key, self.pad, self.brightness, self.mode, self.hue, self.style, self.ps_pad
        );
        if std::fs::write(&tmp, data).is_ok() {
            let _ = std::fs::rename(tmp, path);
        }
    }
    fn rows(&self, phone: bool) -> &'static [i32] {
        match self.page {
            Page::Main if phone => &[100, 164, 228, 268, 308, 350],
            Page::Main => &[118, 198, 248, 298, 350],
            Page::Bird if self.mode == 0 => &[202, 350],
            Page::Bird => &[202, 252, 350],
            _ => &[148, 244, 350],
        }
    }
}
#[no_mangle]
pub(crate) unsafe extern "C" fn app_bindings(p: *const App) -> u64 {
    let a = &*p;
    let o = &a.options;
    let capture = if !o.capture {
        0
    } else if o.page == Page::Keyboard {
        1
    } else {
        2
    };
    u64::from_le_bytes([o.key, capture, 0, 0, o.pad, o.ps_pad, a.settings as u8, 0])
}
impl App {
    pub fn option_path(&self) -> std::path::PathBuf {
        self.path.with_file_name(if self.screen.phone {
            "phone-controls.txt"
        } else {
            "desktop-controls.txt"
        })
    }
    pub fn navigate(&mut self, just: u32) -> bool {
        let click = (self.prior >> 16) & 255;
        let phone = self.screen.phone;
        let ps = self.prior & 8 != 0;
        if !self.settings && !self.g.title && self.g.dead < self.g.finished() {
            return just & 16 == 0;
        }
        let path = self.option_path();
        let o = &mut self.options;
        if o.capture {
            if just & (16 | 256 | 512) != 0 {
                o.capture = false;
                return true;
            }
            let key = (self.prior >> 25) as u8;
            let buttons = (self.prior >> 10) & if ps { 63 } else { 31 };
            if !o.armed {
                o.armed = key == 0 && buttons == 0 && self.prior & 129 == 0;
            } else if o.page == Page::Keyboard && CHOICES.contains(&key) {
                o.key = key;
                o.capture = false;
                o.save(&path);
            } else if o.page == Page::Gamepad && buttons.count_ones() == 1 {
                if ps {
                    o.ps_pad = buttons.trailing_zeros() as u8;
                } else {
                    o.pad = buttons.trailing_zeros() as u8;
                }
                o.capture = false;
                o.save(&path);
            }
            return true;
        }
        if just & 16 != 0 {
            if phone || !self.settings {
                return false;
            }
            self.settings = false;
            o.focus = false;
            return true;
        }
        let select = just & 129 != 0;
        if !self.settings {
            if self.g.title || self.g.dead >= self.g.finished() {
                if just & 32 != 0 || click == 10 {
                    o.focus = false;
                }
                if just & 64 != 0 {
                    o.focus = true;
                }
                if click == 1 || (o.focus && select) {
                    self.settings = true;
                    o.page = Page::Main;
                    o.row = 0;
                    o.focus = false;
                    self.pending = false;
                }
            }
            return true;
        }

        let rows = o.rows(phone);
        let last = rows.len() - 1;
        if just & 256 != 0 {
            o.row = (o.row + last) % rows.len()
        }
        if just & 512 != 0 {
            o.row = (o.row + 1) % rows.len()
        }
        if click != 0 {
            let y = click as i32 + 90;
            let Some(i) = rows.iter().position(|&r| (r - 5..r + 33).contains(&y)) else {
                return true;
            };
            o.row = i;
        }
        let select = select || click != 0;
        let dir = if just & 32 != 0 || self.prior & (1 << 24) != 0 {
            -1
        } else if just & 64 != 0 {
            1
        } else {
            0
        };
        let adjust = if dir == 0 && select { 1 } else { dir };
        let row = o.row;
        if row == last {
            if select {
                if o.page == Page::Main {
                    self.settings = false;
                } else {
                    o.row = phone as usize
                        + match o.page {
                            Page::Bird => 1,
                            Page::Keyboard => 2,
                            _ => 3,
                        };
                    o.page = Page::Main;
                }
            }
            return true;
        }
        match o.page {
            Page::Main if row == 0 => {
                if adjust != 0 {
                    self.volume = (self.volume + adjust * 5).clamp(0, 100);
                    unsafe { crate::gain(self.audio_gain()) };
                    self.save(true);
                    self.play(4);
                }
            }
            Page::Main if phone && row == 1 => {
                if adjust != 0 {
                    o.brightness = (o.brightness as i32 + adjust * 5).clamp(30, 100) as u8;
                    o.save(&path);
                }
            }
            Page::Main => {
                if select {
                    o.page = match row - phone as usize {
                        1 => Page::Bird,
                        2 => Page::Keyboard,
                        _ => Page::Gamepad,
                    };
                    o.row = 0;
                }
            }
            Page::Bird => {
                if adjust != 0 {
                    if row == 0 {
                        o.mode = cycle(o.mode, adjust, 3)
                    } else if o.mode == 1 {
                        o.hue = cycle(o.hue, adjust, 24)
                    } else {
                        o.style = cycle(o.style, adjust, 3)
                    }
                    o.save(&path);
                }
            }
            Page::Keyboard | Page::Gamepad => {
                if row == 1 && select {
                    if o.page == Page::Keyboard {
                        o.key = 32
                    } else if ps {
                        o.ps_pad = 4;
                    } else {
                        o.pad = 0
                    }
                    o.save(&path);
                } else if row == 0 && select {
                    o.capture = true;
                    o.armed = false;
                } else if row == 0 && dir != 0 && o.page == Page::Gamepad {
                    if ps {
                        o.ps_pad = cycle(o.ps_pad, dir, 6)
                    } else {
                        o.pad = cycle(o.pad, dir, 5);
                    }
                    o.save(&path);
                }
            }
        }
        true
    }
    pub fn paint_options(&mut self) {
        let ps = self.prior & 8 != 0;
        let o = &self.options;
        let s = &mut self.screen;
        if !self.settings {
            if (self.g.title || self.g.dead >= self.g.finished()) && self.g.fade == 0 {
                let x = if o.focus { 210 } else { 78 };
                let pulse = 0.5 + 0.5 * (self.clock * 4.5).sin();
                let w = 64 + 4 * (pulse * 4.) as i32;
                s.fill(
                    x - w / 2 - 5,
                    399,
                    w + 10,
                    12,
                    [255, 183, 28],
                    0.15 + 0.28 * pulse,
                );
                s.fill(x - w / 2 - 2, 401, w + 4, 8, INK, 1.);
                s.fill(
                    x - w / 2,
                    403,
                    w,
                    4,
                    [255, 195 + (pulse * 52.) as u8, 38],
                    1.,
                );
                s.fill(x - w / 2 + 2, 403, w - 4, 2, [255, 255, 183], 0.8);
            }
            return;
        }
        s.quads.clear();
        s.sprite(if self.g.day { "bg_day" } else { "bg_night" }, 0, 0);
        s.sprite("land", self.g.land, 400);
        let title = match o.page {
            Page::Main => "SETTINGS",
            Page::Keyboard => "KEYBOARD",
            Page::Gamepad => "GAMEPAD",
            Page::Bird => "BIRD",
        };
        s.sprite(title, 36, 18);
        s.sprite("settings_card", 25, 76);
        let rows = o.rows(s.phone);
        for (i, &y) in rows.iter().enumerate() {
            let active = i == o.row;
            if i == rows.len() - 1 {
                s.sprite("done", 94, y - 6);
                s.label(144, y + 6, 2, "DONE", if active { GREEN } else { INK });
                if active {
                    s.label(110, y + 6, 2, ">", GREEN);
                }
                continue;
            }
            if active {
                s.sprite("selection", 35, y - 6);
            }
            let mut level = None;
            let key = if o.key == 32 {
                "SPACE".into()
            } else {
                (o.key as char).to_string()
            };
            let (name, value) = match o.page {
                Page::Main if i == 0 => {
                    level = Some(self.volume);
                    ("VOLUME", "")
                }
                Page::Main if s.phone && i == 1 => {
                    level = Some(o.brightness as i32);
                    ("BRIGHT", "")
                }
                Page::Main => match i - s.phone as usize {
                    1 => ("BIRD COLOR", ">"),
                    2 => ("KEYBOARD", ">"),
                    _ => ("GAMEPAD", ">"),
                },
                Page::Bird if i == 0 => ("MODE", MODES[o.mode as usize]),
                Page::Bird if o.mode == 1 => ("HUE", ""),
                Page::Bird => ("STYLE", STYLES[o.style as usize]),
                _ if i == 1 => ("RESET", ">"),
                _ if o.capture => ("FLAP", "PRESS"),
                Page::Keyboard => ("FLAP", key.as_str()),
                _ if ps => ("FLAP", PS[o.ps_pad as usize]),
                _ => ("FLAP", PADS[o.pad as usize]),
            };
            s.label(
                50 + name.len() as i32 * 6,
                y + 6,
                2,
                name,
                if active { INK } else { [149, 75, 48] },
            );
            if value == ">" {
                s.label(230, y + 6, 2, ">", if active { GREEN } else { ORANGE });
                continue;
            }
            let arrows = o.page != Page::Keyboard && !o.capture;
            if arrows {
                s.label(136, y + 6, 2, "<", ORANGE);
                s.label(239, y + 6, 2, ">", ORANGE);
            }
            if let Some(n) = level {
                s.digits(n, 187 + n.to_string().len() as i32 * 8, y + 4);
                for j in 0..20 {
                    let c = if j * 5 >= n {
                        [180, 151, 102]
                    } else if i == 0 {
                        [78, 163, 50]
                    } else {
                        [244, 145, 38]
                    };
                    s.fill(54 + j * 9, y + 38, 7, 10, c, 1.);
                }
            } else if name == "HUE" {
                s.fill(164, y + 3, 56, 20, INK, 1.);
                s.fill(166, y + 5, 52, 16, hue(o.hue as f32 / 24.), 1.);
            } else {
                s.label(187, y + 6, 2, value, if o.capture { GREEN } else { INK });
            }
        }
        let mut tip = "LEFT / RIGHT   ADJUST";
        match o.page {
            Page::Main if s.phone && o.row == 1 => tip = "PHONE BRIGHTNESS",
            Page::Bird => {
                let f = [0, 1, 2, 1][(self.clock * 8.) as usize % 4];
                let c = if o.mode == 0 {
                    (self.clock as i32 / 2) % 3
                } else {
                    0
                };
                s.sprite(
                    &format!("bird{c}_{f}"),
                    120,
                    114 + ((self.clock * 4.).sin() * 4.) as i32,
                );
                if o.mode == 0 {
                    s.label(144, 275, 2, "DEFAULT", INK);
                    s.label(144, 302, 1, "NEW COLOR EACH RUN", INK);
                }
                if o.mode == 1 {
                    for i in 0..24 {
                        let x = 60 + i * 7;
                        if i == o.hue as i32 {
                            s.fill(x - 1, 301, 9, 20, INK, 1.)
                        }
                        s.fill(x, 304, 6, 14, hue(i as f32 / 24.), 1.);
                    }
                }
                if o.mode == 2 {
                    s.label(
                        144,
                        306,
                        1,
                        ["SMOOTH COLOR BLEND", "SOFT LIGHT PULSE", "COLOR STEPS"][o.style as usize],
                        INK,
                    );
                }
            }
            Page::Keyboard | Page::Gamepad => {
                s.label(
                    144,
                    199,
                    1,
                    if o.capture {
                        "PRESS A NEW INPUT"
                    } else {
                        "SELECT FLAP TO REBIND"
                    },
                    INK,
                );
                s.label(
                    144,
                    216,
                    1,
                    if o.page == Page::Keyboard {
                        "SPACE / A TO Z EXCEPT WASD / 0 TO 9"
                    } else {
                        if ps {
                            "SQUARE TRI CROSS L1 R1 TOUCH"
                        } else {
                            "X / Y / A / LB / RB"
                        }
                    },
                    INK,
                );
                tip = if o.capture {
                    if ps && o.page == Page::Gamepad {
                        "CIRCLE TO CANCEL"
                    } else {
                        "BACK TO CANCEL"
                    }
                } else {
                    if ps && o.page == Page::Gamepad {
                        "PS5 / CROSS TO CONFIRM"
                    } else {
                        "SELECT TO CONFIRM"
                    }
                };
            }
            _ => {}
        }
        s.label(144, 430, 1, tip, INK);
    }
}
