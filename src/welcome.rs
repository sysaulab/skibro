use crate::helpers::draw_fg;
use ratatui::{layout::Rect, style::Color};

pub struct MenuFlake {
    x: f32,
    y: f32,
    vy: f32,
    sway_phase: f32,
    sway_amp: f32,
    glyph: char,
}

pub const VERTICAL_EIGHTHS: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

pub struct WelcomeSnow {
    flakes: Vec<MenuFlake>,
    /// Accumulation depth in vertical 1/8th steps per column above the menu box top
    piles: Vec<u8>,
    box_x: i32,
    box_y: i32,
    box_w: i32,
    view_w: i32,
    view_h: i32,
    rng_state: u64,
}

impl WelcomeSnow {
    pub fn new(seed: u64) -> Self {
        let mut s = Self {
            flakes: Vec::new(),
            piles: Vec::new(),
            box_x: 0,
            box_y: 0,
            box_w: 0,
            view_w: 0,
            view_h: 0,
            rng_state: seed,
        };
        s.seed_initial_flakes(65);
        s
    }

    pub fn next_f32(&mut self) -> f32 {
        self.rng_state ^= self.rng_state << 13;
        self.rng_state ^= self.rng_state >> 7;
        self.rng_state ^= self.rng_state << 17;
        (self.rng_state as f32) / (u64::MAX as f32)
    }

    pub fn clear_piles(&mut self) {
        self.piles.fill(0);
    }

    pub fn sync_geometry(&mut self, view_w: i32, view_h: i32, box_x: i32, box_y: i32, box_w: i32) {
        let size_changed = self.view_w != view_w || self.view_h != view_h;
        self.view_w = view_w;
        self.view_h = view_h;
        self.box_x = box_x;
        self.box_y = box_y;
        self.box_w = box_w;

        if self.piles.len() != box_w.max(0) as usize {
            self.piles = vec![0; box_w.max(0) as usize];
        }

        if size_changed && view_w > 0 && view_h > 0 {
            let max_x = view_w as f32;
            let half_h = view_h as f32 * 0.5;
            let n = self.flakes.len();
            for i in 0..n {
                let new_x = self.flakes[i].x.rem_euclid(max_x);
                let new_y = if self.flakes[i].y >= view_h as f32 {
                    self.next_f32() * half_h
                } else {
                    self.flakes[i].y
                };
                self.flakes[i].x = new_x;
                self.flakes[i].y = new_y;
            }
        }
    }

    pub fn seed_initial_flakes(&mut self, count: usize) {
        let glyphs = ['❄', '❅', '*', '·', '•'];
        for i in 0..count {
            let r1 = self.next_f32();
            let r2 = self.next_f32();
            let r3 = self.next_f32();
            let r4 = self.next_f32();
            let g_idx = ((self.next_f32() * glyphs.len() as f32) as usize).min(glyphs.len() - 1);
            self.flakes.push(MenuFlake {
                x: r1 * 120.0,
                y: r2 * 36.0 - (i as f32 * 0.25),
                vy: 4.5 + r3 * 6.5,
                sway_phase: r4 * std::f32::consts::TAU,
                sway_amp: 2.0 + r3 * 4.5,
                glyph: glyphs[g_idx],
            });
        }
    }

    pub fn update(&mut self, dt: f32, elapsed: f32) {
        if self.view_w <= 0 || self.view_h <= 0 {
            return;
        }
        let w_f = self.view_w as f32;
        let h_f = self.view_h as f32;
        let box_left = self.box_x;
        let box_right = self.box_x + self.box_w;
        let box_top = self.box_y;

        for idx in 0..self.flakes.len() {
            let sway =
                (elapsed * 2.1 + self.flakes[idx].sway_phase).cos() * self.flakes[idx].sway_amp;
            self.flakes[idx].x += sway * dt;
            self.flakes[idx].y += self.flakes[idx].vy * dt;

            if self.flakes[idx].x < 0.0 {
                self.flakes[idx].x += w_f;
            } else if self.flakes[idx].x >= w_f {
                self.flakes[idx].x -= w_f;
            }

            let fx = self.flakes[idx].x as i32;
            let fy = self.flakes[idx].y as i32;

            if self.box_w > 0 && fx >= box_left && fx < box_right {
                let col_idx = (fx - box_left) as usize;
                let pile_eighths = self.piles[col_idx];
                let pile_rows = (pile_eighths / 8) as i32;
                let landing_row = box_top - pile_rows;

                if fy >= landing_row && fy <= landing_row + 1 {
                    let add_eighths =
                        if self.flakes[idx].glyph == '❄' || self.flakes[idx].glyph == '❅' {
                            3
                        } else {
                            2
                        };
                    self.piles[col_idx] = self.piles[col_idx].saturating_add(add_eighths).min(32);

                    if self.piles[col_idx] >= 6 {
                        let left_val = if col_idx > 0 {
                            self.piles[col_idx - 1]
                        } else {
                            u8::MAX
                        };
                        let right_val = if col_idx + 1 < self.piles.len() {
                            self.piles[col_idx + 1]
                        } else {
                            u8::MAX
                        };
                        if left_val < self.piles[col_idx] && left_val <= right_val {
                            self.piles[col_idx] -= 1;
                            self.piles[col_idx - 1] =
                                self.piles[col_idx - 1].saturating_add(1).min(32);
                        } else if right_val < self.piles[col_idx] {
                            self.piles[col_idx] -= 1;
                            self.piles[col_idx + 1] =
                                self.piles[col_idx + 1].saturating_add(1).min(32);
                        }
                    }

                    let r_x = self.next_f32() * w_f;
                    let r_vy = 4.5 + self.next_f32() * 6.5;
                    self.flakes[idx].x = r_x;
                    self.flakes[idx].y = -1.0 - self.next_f32() * 5.0;
                    self.flakes[idx].vy = r_vy;
                    continue;
                }
            }

            if self.flakes[idx].y >= h_f {
                let r_x = self.next_f32() * w_f;
                let r_vy = 4.5 + self.next_f32() * 6.5;
                self.flakes[idx].x = r_x;
                self.flakes[idx].y = -1.0 - self.next_f32() * 4.0;
                self.flakes[idx].vy = r_vy;
            }
        }
    }

    pub fn render_piles_and_flakes(&self, buf: &mut ratatui::buffer::Buffer, area: Rect) {
        let snow_fg = Color::Rgb(245, 250, 255);

        // Render vertical 1/8th-stepped snow bars packing along the top edge of the box
        for (i, &eighths) in self.piles.iter().enumerate() {
            if eighths == 0 {
                continue;
            }
            let x = self.box_x + i as i32;
            let full_rows = (eighths / 8) as i32;
            let rem = (eighths % 8) as usize;

            for r in 0..full_rows {
                let y = self.box_y - 1 - r;
                if y >= 0 {
                    draw_fg(buf, area, x, y, VERTICAL_EIGHTHS[8], snow_fg);
                }
            }
            if rem > 0 {
                let y = self.box_y - 1 - full_rows;
                if y >= 0 {
                    draw_fg(buf, area, x, y, VERTICAL_EIGHTHS[rem], snow_fg);
                }
            }
        }

        for flake in &self.flakes {
            let fx = flake.x as i32;
            let fy = flake.y as i32;
            if fx >= 0 && fy >= 0 && fx < self.view_w && fy < self.view_h {
                let on_pile = self.box_w > 0
                    && fx >= self.box_x
                    && fx < self.box_x + self.box_w
                    && fy < self.box_y
                    && {
                        let col_idx = (fx - self.box_x) as usize;
                        let pile_rows = (self.piles[col_idx] as i32 + 7) / 8;
                        fy >= self.box_y - pile_rows
                    };
                if !on_pile {
                    let fg = if flake.glyph == '·' {
                        Color::Rgb(195, 220, 245)
                    } else {
                        snow_fg
                    };
                    draw_fg(buf, area, fx, fy, flake.glyph, fg);
                }
            }
        }
    }
}
