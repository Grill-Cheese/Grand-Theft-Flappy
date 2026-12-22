#[derive(Default)]
pub struct Game {
    pub seed_y: i32,
    pub seed_z: i32,
    pub day: bool,
    pub color: i32,
    pub x: [i32; 3],
    pub bottom: [i32; 3],
    pub warm: bool,
    pub land: i32,
    pub y: i32,
    pub speed: f32,
    pub gravity: f32,
    pub angle: f32,
    pub spin: f32,
    pub title: bool,
    pub pressed: bool,
    pub fade: i32,
    pub idle: i32,
    pub flight: i32,
    pub wing: i32,
    pub score: i32,
    pub best: i32,
    pub old: i32,
    pub dead: i32,
    pub pipe: bool,
    pub events: i32,
    pub bounce: i32,
    pub bounce_v: f32,
    pub spark: [i32; 2],
}
impl Game {
    pub fn new(seed: i32, best: i32) -> Self {
        let mut g = Self {
            seed_y: seed % 32000,
            seed_z: seed % 65535,
            x: [79, 236, 393],
            bottom: [274; 3],
            best,
            ..Self::default()
        };
        g.reset(true);
        g
    }
    fn random(&mut self) -> i32 {
        self.seed_z = 36969i32
            .wrapping_mul(self.seed_z & 65535)
            .wrapping_add(self.seed_z >> 16);
        self.seed_y = (self.seed_y & 65535) * 18000 + (self.seed_y >> 16);
        (self.seed_z << 16).wrapping_add(self.seed_y).wrapping_abs()
    }
    pub fn reset(&mut self, title: bool) {
        self.day = self.random() % 10 > 3;
        self.color = self.random() % 3;
        if !title {
            self.color = self.random() % 3;
        }
        self.old = self.best;
        self.title = title;
        self.pressed = false;
        self.fade = 0;
        self.idle = 0;
        self.flight = 0;
        self.dead = 0;
        self.score = 0;
        self.land = 0;
        self.warm = true;
        self.y = 246;
        self.speed = 0.;
        self.angle = 0.;
        self.gravity = 1.;
        self.wing = 0;
        self.pipe = false;
        self.bounce = -1;
        self.bounce_v = -2.;
    }
    pub fn finished(&self) -> i32 {
        if self.score == 0 {
            124
        } else {
            154
        }
    }
    pub fn frame(&self) -> i32 {
        if self.flight != 0 && self.wing >= 36 {
            return 1;
        }
        [0, 1, 2, 1][(self.wing / if self.flight == 0 { 7 } else { 3 } % 4) as usize]
    }
    fn pipes(&mut self) {
        for x in &mut self.x {
            *x -= 2
        }
        if !self.warm && (79..=80).contains(&self.x[0]) {
            self.score += 1;
            self.events |= 512;
        }
        if self.x[0] < -52 {
            self.x = [self.x[1], self.x[2], self.x[2] + 157];
            self.bottom = [self.bottom[1], self.bottom[2], 180 + self.random() % 180];
            if self.warm {
                self.warm = false;
                self.x[0] = -52;
                self.x[1] = -52;
            }
        }
    }
    pub fn tick(&mut self, tap: bool) {
        self.events = if self.title && self.idle == 0 { 64 } else { 0 };
        if self.fade > 0 {
            self.fade += 1;
            if self.fade == 29 {
                self.events |= 128
            }
            if self.fade == 30 {
                self.reset(false);
            }
        } else if self.pressed {
            self.pressed = false;
            self.fade = 1;
            self.events |= 1024;
        } else if tap && (self.title || self.dead >= self.finished()) {
            self.pressed = true;
        } else if tap && self.dead == 0 && self.idle >= 30 && self.y >= 0 {
            self.speed = -5.;
            self.gravity = 0.3;
            self.spin = -10.;
            self.wing = 0;
            self.flight = self.flight.max(1);
            self.events |= 8192;
        }
        if self.dead == 0 {
            self.land = (self.land - 2) % 24
        }
        self.wing += 1;
        if self.flight == 0 {
            self.idle += 1;
            return;
        }
        if self.dead == 0 {
            self.pipes()
        }
        self.flight += 1;
        self.speed = (self.speed + self.gravity).min(8.);
        self.y = (self.y as f32 + self.speed) as i32;
        if self.y > 380 {
            self.y = 380;
            self.speed = 0.;
            self.gravity = 0.;
        }
        self.angle = (self.angle + self.spin).clamp(-20., 90.);
        self.spin += 0.4;
        if self.dead == 0 {
            self.pipe = self.y < 380
                && !self.warm
                && (0..2).any(|i| {
                    let x = self.x[i];
                    let b = self.bottom[i];
                    x <= 100
                        && x + 52 >= 80
                        && ((self.y + 20 >= b - 416 && self.y <= b - 96)
                            || (self.y + 20 >= b && self.y <= b + 320))
                });
            if self.pipe || self.y >= 380 {
                self.dead = 1;
                self.events |= 4096
            }
        } else {
            self.dead += 1;
            if self.dead == 18 && self.pipe {
                self.events |= 2048
            }
            if self.dead == 35 {
                self.events |= 1281
            }
            if self.dead >= 35 {
                if self.bounce < 0 {
                    self.bounce = (self.bounce as f32 + self.bounce_v) as i32;
                    self.bounce_v += 0.25
                } else {
                    self.bounce = 0
                }
            }
            if self.dead == 94 {
                self.events |= 1024
            }
            if self.dead == 153 && self.score > 0 {
                self.events |= 1;
                self.best = self.best.max(self.score)
            }
            if self.score >= 10 && self.dead >= 183 && (self.dead - 153) % 30 == 0 {
                self.spark = [self.random() % 50, self.random() % 50]
            }
        }
    }
}
