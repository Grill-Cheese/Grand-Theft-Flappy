mod game;
mod lettering;
mod options;
mod render;
use game::Game;
use render::Screen;
use std::{
    ffi::c_void,
    path::PathBuf,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
extern "C" {
    fn bridge_init(h: *const c_void, i: *mut c_void) -> i32;
    fn bridge_stop(h: *const c_void);
    fn desktop();
    fn sound(index: i32, data: *const u8, len: u32, gain: f32);
    fn gain(volume: f32);
}
#[no_mangle]
pub unsafe extern "C" fn vise_plugin_init(h: *const c_void, i: *mut c_void) -> i32 {
    bridge_init(h, i)
}
#[no_mangle]
pub unsafe extern "C" fn vise_plugin_shutdown(h: *const c_void) {
    bridge_stop(h)
}
pub fn standalone() {
    unsafe { desktop() }
}
extern "C" {
    fn local_resource(id: u16, len: *mut u32) -> *const u8;
}
fn resource(id: u16) -> &'static [u8] {
    let mut len = 0;
    let data = unsafe { local_resource(id, &mut len) };
    if data.is_null() || len == 0 {
        return &[];
    }
    // RCDATA is owned by this module and stays mapped for its lifetime.
    unsafe { std::slice::from_raw_parts(data, len as usize) }
}
struct App {
    g: Game,
    screen: Screen,
    icon: Vec<u8>,
    iw: u32,
    ih: u32,
    volume: i32,
    path: PathBuf,
    last: Instant,
    remain: f64,
    prior: u32,
    pending: bool,
    settings: bool,
    toast: i32,
    options: options::Options,
}
impl App {
    fn new() -> Self {
        let path = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("FlappyBirdVISE")
            .join("settings.txt");
        let s = std::fs::read_to_string(&path).unwrap_or_default();
        let mut parts = s.split_whitespace();
        let best = parts
            .next()
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(0)
            .clamp(0, 99999999);
        let volume = parts
            .next()
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(70)
            .clamp(0, 100);
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i32;
        let (iw, ih, icon) = render::decode(resource(103));
        Self {
            g: Game::new(seed, best),
            screen: Screen::new(),
            icon,
            iw,
            ih,
            volume,
            options: options::Options::load(&path.with_file_name("desktop-controls.txt")),
            path,
            last: Instant::now(),
            remain: 0.,
            prior: 0,
            pending: false,
            settings: false,
            toast: 0,
        }
    }
    fn refresh(&mut self, volume: bool) {
        if let Ok(content) = std::fs::read_to_string(&self.path) {
            let mut fields = content.split_whitespace().flat_map(str::parse::<i32>);
            if let (Some(best), Some(level)) = (fields.next(), fields.next()) {
                self.g.best = self.g.best.max(best.clamp(0, 99999999));
                if volume {
                    self.volume = level.clamp(0, 100);
                }
            }
        }
    }
    fn save(&mut self, volume_changed: bool) {
        self.refresh(!volume_changed);
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let temp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        if std::fs::write(&temp, format!("{} {}\n", self.g.best, self.volume)).is_ok() {
            let _ = std::fs::rename(&temp, &self.path);
        }
    }
    fn play(&self, i: usize) {
        if self.volume > 0 {
            let s = resource(104 + i as u16);
            unsafe {
                sound(
                    i as i32,
                    s.as_ptr(),
                    s.len() as u32,
                    self.volume as f32 / 100.,
                )
            }
        }
    }
    fn step(&mut self, keys: u32, restart: bool) -> bool {
        let now = Instant::now();
        if restart {
            if self.screen.phone {
                self.refresh(true);
            }
            self.options = options::Options::load(&self.option_path());
            self.last = now;
            self.remain = 0.;
            self.prior = keys;
            self.pending = false;
            self.settings = false;
            self.toast = 0;
            self.g.reset(true)
        }
        let dt = now.duration_since(self.last).as_secs_f64().min(0.15);
        self.last = now;
        let just = keys & !self.prior;
        let bindings_before = self.options;
        self.prior = keys;
        let was_menu = self.settings;
        if !self.navigate(just) {
            return false;
        }
        // A held button can acquire a new action during a swap.
        if self.options.changed(bindings_before) {
            self.prior |= 15;
        }
        if !self.settings && !was_menu {
            self.pending |= just & 1 != 0
                || ((self.g.title || self.g.dead >= self.g.finished())
                    && (just & 128 != 0 || (just >> 16) & 255 == 10));
            self.remain += dt * 60.;
            while self.remain >= 1. {
                self.remain -= 1.;
                self.toast = (self.toast - 1).max(0);
                let old = self.g.best;
                self.g.tick(std::mem::take(&mut self.pending));
                for i in 0..5 {
                    if self.g.events & (512 << i) != 0 {
                        self.play(i)
                    }
                }
                if old != self.g.best {
                    self.save(false)
                }
            }
        }
        if !self.settings {
            self.screen.draw(&self.g);
        }
        self.paint_options();
        if self.toast > 0 && !self.settings {
            let s = &mut self.screen;
            let y = 28;
            s.fill(34, y, 220, 52, [32, 38, 42], 0.94);
            s.fill(37, y + 3, 214, 46, [240, 221, 144], 1.);
            s.fill(48, y + 21, 7, 10, [72, 58, 50], 1.);
            for i in 0..6 {
                s.fill(54 + i, y + 20 - i, 1, 12 + 2 * i, [72, 58, 50], 1.)
            }
            for i in 0..10 {
                s.fill(
                    71 + i * 11,
                    y + 15,
                    8,
                    22,
                    if i * 10 < self.volume {
                        [78, 163, 50]
                    } else {
                        [180, 151, 102]
                    },
                    1.,
                )
            }
            s.digits(self.volume, 239, y + 16);
        }
        true
    }
}
#[no_mangle]
extern "C" fn app_new() -> *mut App {
    if (101..=108).any(|id| resource(id).is_empty()) {
        return std::ptr::null_mut();
    }
    Box::into_raw(Box::new(App::new()))
}
#[no_mangle]
unsafe extern "C" fn app_free(p: *mut App) {
    drop(Box::from_raw(p))
}
#[no_mangle]
unsafe extern "C" fn app_icon(p: *mut App, w: *mut u32, h: *mut u32) -> *const u8 {
    *w = (*p).iw;
    *h = (*p).ih;
    (*p).icon.as_ptr()
}
#[no_mangle]
unsafe extern "C" fn app_step(p: *mut App, keys: u32, restart: i32) -> *const u8 {
    let a = &mut *p;
    if a.step(keys, restart != 0) {
        a.screen.pixels.as_ptr()
    } else {
        std::ptr::null()
    }
}
#[no_mangle]
unsafe extern "C" fn phone_atlas(p: *mut App) -> *const u8 {
    let a = &mut *p;
    a.screen.phone = true;
    a.options = options::Options::load(&a.option_path());
    a.screen.prepare_phone_atlas()
}
#[no_mangle]
unsafe extern "C" fn corrected_atlas(p: *mut App, out: *mut u8) {
    let a = &*p;
    let buf = std::slice::from_raw_parts_mut(out, 2048 * 2048 * 4);
    buf.copy_from_slice(&a.screen.atlas);
    lettering::compensate(buf);
}
#[no_mangle]
unsafe extern "C" fn phone_draws(p: *mut App, count: *mut u32) -> *const render::Quad {
    let q = &(*p).screen.quads;
    *count = q.len() as u32;
    q.as_ptr()
}
