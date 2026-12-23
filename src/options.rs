use crate::App;

const PADS: [&str; 5] = ["X", "RB", "LB", "Y", "A"];
const LABELS: [&str; 4] = ["FLAP", "LOUDER", "QUIETER", "MENU"];
const DEFAULT_KEYS: [u8; 4] = [32, 38, 40, 86];
const DEFAULT_PAD: [u8; 4] = [0, 1, 2, 3];
const CHOICES: &[u8] = b" BCEFGHIJKLMNOPQRTUVXYZ0123456789";
fn allowed(action: usize, v: u8) -> bool {
    CHOICES.contains(&v) || (action == 1 && v == 38) || (action == 2 && v == 40)
}
fn keyname(v: u8) -> String {
    match v {
        32 => "SPACE".into(),
        38 => "UP".into(),
        40 => "DOWN".into(),
        _ => (v as char).to_string(),
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Options {
    pub gta: bool,
    keys: [u8; 4],
    pad: [u8; 4],
    page: u8,
    row: usize,
    pub focus: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            gta: true,
            keys: DEFAULT_KEYS,
            pad: DEFAULT_PAD,
            page: 0,
            row: 0,
            focus: false,
        }
    }
}
impl Options {
    pub fn changed(&self, prev: Self) -> bool {
        self.keys != prev.keys || self.pad != prev.pad
    }
    pub fn load(path: &std::path::Path) -> Self {
        let mut o = Self::default();
        if let Ok(data) = std::fs::read_to_string(path) {
            let Ok(v) = data
                .split_whitespace()
                .map(str::parse::<u8>)
                .collect::<Result<Vec<_>, _>>()
            else {
                return o;
            };
            if v.len() == 9
                && v[0] <= 1
                && (0..4).all(|i| {
                    allowed(i, v[i + 1])
                        && v[i + 5] < 5
                        && !v[1..1 + i].contains(&v[i + 1])
                        && !v[5..5 + i].contains(&v[i + 5])
                })
            {
                o.gta = v[0] != 0;
                o.keys.copy_from_slice(&v[1..5]);
                o.pad.copy_from_slice(&v[5..9]);
            }
        }
        o
    }
    fn save(&self, path: &std::path::Path) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let data = std::iter::once(self.gta as u8)
            .chain(self.keys)
            .chain(self.pad)
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        if std::fs::write(&tmp, data).is_ok() {
            let _ = std::fs::rename(tmp, path);
        }
    }
    fn change(&mut self, dir: i32) {
        let r = self.row;
        if self.page == 1 {
            let mut choices = CHOICES.to_vec();
            if r == 1 || r == 2 {
                choices.push(DEFAULT_KEYS[r]);
            }
            let mut i = choices.iter().position(|&k| k == self.keys[r]).unwrap();
            loop {
                i = (i as i32 + dir).rem_euclid(choices.len() as i32) as usize;
                if !self.keys.contains(&choices[i]) {
                    self.keys[r] = choices[i];
                    break;
                }
            }
        } else {
            let next = (self.pad[r] as i32 + dir).rem_euclid(5) as u8;
            if let Some(i) = self.pad.iter().position(|&k| k == next) {
                self.pad.swap(r, i)
            } else {
                self.pad[r] = next;
            }
        }
    }
}
#[no_mangle]
pub(crate) unsafe extern "C" fn app_bindings(p: *const App) -> u64 {
    let a = &*p;
    let o = &a.options;
    u64::from_le_bytes([
        o.keys[0],
        o.keys[1],
        o.keys[2],
        o.keys[3],
        o.pad[0] | o.pad[1] << 4,
        o.pad[2] | o.pad[3] << 4,
        a.settings as u8,
        o.gta as u8,
    ])
}
impl App {
    pub fn option_path(&self) -> std::path::PathBuf {
        self.path.with_file_name(if self.screen.phone {
            "phone-controls.txt"
        } else {
            "desktop-controls.txt"
        })
    }
    fn menu_count(&self) -> usize {
        if self.options.page != 0 {
            6
        } else if self.screen.phone {
            5
        } else {
            4
        }
    }
    fn change_volume(&mut self, dir: i32) {
        self.volume = (self.volume + dir * 10).clamp(0, 100);
        self.toast = 75;
        unsafe { crate::gain(self.volume as f32 / 100.) };
        self.save(true);
        if self.settings {
            self.play(4)
        }
    }
    fn row_y(&self, i: usize) -> i32 {
        if self.options.page != 0 {
            150 + i as i32 * 40
        } else if self.screen.phone {
            [150, 230, 270, 310, 350][i]
        } else {
            [166, 246, 290, 350][i]
        }
    }
    pub fn navigate(&mut self, just: u32) -> bool {
        let click = (just >> 16) & 255;
        let home = self.g.title || self.g.dead >= self.g.finished();
        if just & 16 != 0 {
            if self.screen.phone || !self.settings {
                return false;
            }
            self.settings = false;
            self.options.focus = false;
            return true;
        }
        if !self.settings && home {
            if just & 32 != 0 {
                self.options.focus = false
            }
            if just & 64 != 0 {
                self.options.focus = true
            }
        }
        if just & 8 != 0
            || (!self.settings
                && home
                && (click == 1 || (self.options.focus && just & (1 | 128) != 0)))
        {
            self.settings = !self.settings;
            self.options.page = 0;
            self.options.row = 0;
            self.options.focus = false;
            self.pending = false;
            self.toast = 0;
            return true;
        }
        if !self.settings {
            if just & 6 != 0 {
                self.change_volume(if just & 2 != 0 { 1 } else { -1 })
            }
            return true;
        }
        let count = self.menu_count();
        let path = self.option_path();
        let click = if click != 0 {
            // Desktop sends the pointer Y relative to the card top.
            let y = click as i32 + 140;
            let Some(row) =
                (0..count).find(|&i| (self.row_y(i) - 4..self.row_y(i) + 32).contains(&y))
            else {
                return true;
            };
            row as u32 + 2
        } else {
            0
        };
        let o = &mut self.options;
        if just & 256 != 0 {
            o.row = (o.row + count - 1) % count
        }
        if just & 512 != 0 {
            o.row = (o.row + 1) % count
        }
        if click >= 2 && click as usize <= count + 1 {
            o.row = click as usize - 2;
        }
        let select = just & (1 | 128) != 0 || click >= 2;
        let dir = if just & 32 != 0 || just & (1 << 24) != 0 {
            -1
        } else if just & 64 != 0 || select {
            1
        } else {
            0
        };
        let row = o.row;
        if o.page == 0 && row == 0 {
            let delta = if just & 768 != 0 {
                0
            } else if just & 2 != 0 {
                1
            } else if just & 4 != 0 {
                -1
            } else {
                dir
            };
            if delta != 0 {
                self.change_volume(delta);
                self.toast = 0;
            }
        } else if select && row == count - 1 {
            if o.page == 0 {
                self.settings = false;
                o.focus = false;
            } else {
                o.row = (if self.screen.phone { 1 } else { 0 }) + o.page as usize;
                o.page = 0;
            }
        } else if o.page == 0 {
            if self.screen.phone && row == 1 && dir != 0 {
                o.gta = !o.gta;
                o.save(&path)
            } else if select && row < count - 1 {
                o.page = (row - self.screen.phone as usize) as u8;
                o.row = 0;
            }
        } else if row < 4 && dir != 0 {
            o.change(dir);
            o.save(&path);
        } else if row == 4 && select {
            if o.page == 1 {
                o.keys = DEFAULT_KEYS
            } else {
                o.pad = DEFAULT_PAD
            }
            o.save(&path);
        }
        true
    }
    pub fn paint_options(&mut self) {
        let count = self.menu_count();
        let rows: [i32; 6] = std::array::from_fn(|i| self.row_y(i.min(count - 1)));
        let o = &self.options;
        let s = &mut self.screen;
        if !self.settings {
            if (self.g.title || self.g.dead >= self.g.finished()) && self.g.fade == 0 {
                if self.g.title {
                    s.label(
                        144,
                        282,
                        2,
                        &format!("MENU {} / {}", keyname(o.keys[3]), PADS[o.pad[3] as usize]),
                        [220, 132, 0],
                    );
                }
                if o.focus {
                    s.fill(182, 402, 56, 3, GREEN, 1.);
                }
            }
            return;
        }
        s.quads.clear();
        s.sprite(if self.g.day { "bg_day" } else { "bg_night" }, 0, 0);
        s.sprite("land", self.g.land, 400);
        let title = match o.page {
            1 => "KEYBOARD",
            2 => "GAMEPAD",
            _ => "SETTINGS",
        };
        s.sprite(title, 36, 62);
        s.sprite("settings_card", 25, 120);
        for i in 0..count {
            let y = rows[i];
            let (name, value) = if o.page == 0 {
                if i == 0 {
                    ("VOLUME", self.volume.to_string())
                } else if i == count - 1 {
                    ("DONE", String::new())
                } else {
                    match i + if s.phone { 0 } else { 1 } {
                        1 => ("COLOR", if o.gta { "GTA".into() } else { "ORIG".into() }),
                        2 => ("KEYBOARD", ">".into()),
                        _ => ("GAMEPAD", ">".into()),
                    }
                }
            } else if i < 4 {
                (
                    LABELS[i],
                    if o.page == 1 {
                        keyname(o.keys[i])
                    } else {
                        PADS[o.pad[i] as usize].to_owned()
                    },
                )
            } else if i == 4 {
                ("RESET", String::new())
            } else {
                ("DONE", String::new())
            };
            if i == count - 1 {
                s.sprite("done", 94, y - 6);
                s.label(144, y + 6, 2, "DONE", if i == o.row { GREEN } else { INK });
                if i == o.row {
                    s.label(110, y + 6, 2, ">", GREEN);
                }
                continue;
            }
            if i == o.row {
                s.sprite("selection", 35, y - 6);
            }
            s.label(
                50 + name.len() as i32 * 6,
                y + 6,
                2,
                name,
                if i == o.row { INK } else { [149, 75, 48] },
            );
            if value == ">" || value.is_empty() {
                s.label(230, y + 6, 2, ">", if i == o.row { GREEN } else { ORANGE });
            } else {
                s.label(163, y + 6, 2, "<", ORANGE);
                s.label(237, y + 6, 2, ">", ORANGE);
                if o.page == 0 && i == 0 {
                    s.digits(self.volume, 200 + value.len() as i32 * 8, y + 4);
                } else {
                    s.label(200, y + 6, 2, &value, INK);
                }
            }
        }
        if o.page == 0 {
            for i in 0..10 {
                s.fill(
                    54 + i * 18,
                    rows[0] + 43,
                    15,
                    12,
                    if i * 10 < self.volume {
                        [78, 163, 50]
                    } else {
                        [180, 151, 102]
                    },
                    1.,
                );
            }
        }
        s.label(
            144,
            430,
            1,
            if o.page == 2 {
                "LEFT / RIGHT   SWAP BUTTONS"
            } else {
                "LEFT / RIGHT   ADJUST"
            },
            INK,
        );
    }
}
const INK: [u8; 3] = [83, 56, 71];
const GREEN: [u8; 3] = [0, 158, 65];
const ORANGE: [u8; 3] = [210, 82, 27];
