use crate::cli::{Cli, SkiStyle};
use crate::helpers::{draw_fg, set_cell};
use crate::types::{GameState, ObjKind, WorldObj};
use crate::welcome::WelcomeSnow;
use gilrs::GamepadId;
use ratatui::{
    Frame,
    style::{Color, Modifier, Style},
};

pub struct Game {
    pub style: SkiStyle,

    // Spatial state
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
    pub heading: f32,
    pub edge_angle: f32,
    pub tucking: bool,

    // Airtime, jumps & stability state
    pub airborne: bool,
    pub air_time: f32,
    pub last_air_duration: f32,
    pub best_jump_dist: f32,
    pub score: u32,
    pub landing_feedback: Option<(String, f32)>,

    // Course & timers
    pub objects: Vec<WorldObj>,
    pub finish_z: f32,
    pub elapsed: f32,
    pub penalties: usize,
    pub total_gates: usize,
    pub next_gate_idx: usize,
    pub screen_shake: f32,
    pub state: GameState,

    // Welcome screen snow
    pub welcome_snow: WelcomeSnow,

    // Config & input
    pub deadzone: f32,
    pub pitch: f32,
    pub active_gamepad: Option<GamepadId>,
}

impl Game {
    fn terrain_height(&self, z: f32) -> f32 {
        match self.style {
            SkiStyle::Slalom => {
                let base_drop = -0.34 * self.pitch * z;
                let roller_1 = (z * 0.022).sin() * 1.6;
                let roller_2 = (z * 0.055 + 1.1).cos() * 0.6;
                base_drop + roller_1 + roller_2
            }
            SkiStyle::Downhill => {
                let base_drop = -0.42 * self.pitch * z;
                let roller_1 = (z * 0.025).sin() * 2.4;
                let roller_2 = (z * 0.06 + 0.6).cos() * 1.0;
                base_drop + roller_1 + roller_2
            }
            SkiStyle::Jump => {
                let base_drop = -0.38 * self.pitch * z;
                let cycle = 220.0;
                let local_z = z.rem_euclid(cycle);
                let ramp = if local_z > 145.0 && local_z <= 175.0 {
                    let t = (local_z - 145.0) / 30.0;
                    t * t * 4.2
                } else if local_z > 175.0 && local_z <= 220.0 {
                    let t = (local_z - 175.0) / 45.0;
                    4.2 - t * 11.5
                } else {
                    0.0
                };
                let waves = (z * 0.02).sin() * 1.1;
                base_drop + ramp + waves
            }
            SkiStyle::Freeride => {
                let base_drop = -0.37 * self.pitch * z;
                let big_rollers = (z * 0.03).sin() * 3.1;
                let chop = (z * 0.085 + 0.4).cos() * 1.1;
                base_drop + big_rollers + chop
            }
        }
    }

    fn terrain_slope(&self, z: f32) -> f32 {
        let eps = 0.25;
        (self.terrain_height(z + eps) - self.terrain_height(z - eps)) / (2.0 * eps)
    }

    pub fn new(cli: &Cli, style: SkiStyle, initial_state: GameState) -> Self {
        let mut objects = Vec::new();
        let pitch = cli.pitch.clamp(0.5, 2.5);

        let seed_base: u64 = 0x5EED_2026_1201 ^ (style as u64).wrapping_mul(0x9E37_79B9);
        let mut seed = seed_base;
        let mut next_rand = || -> f32 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed as f32) / (u64::MAX as f32)
        };

        let (gate_count, gate_spacing, gate_width, swing_amp, corridor_half_width, finish_z) =
            match style {
                SkiStyle::Slalom => {
                    let spacing = 108.0;
                    let start = 75.0;
                    let end = start + (cli.gates as f32) * spacing + 60.0;
                    (cli.gates, spacing, 10.5, 11.5, 20.0, end)
                }
                SkiStyle::Downhill => {
                    let count = (cli.gates / 2).max(8);
                    let spacing = 140.0;
                    let start = 80.0;
                    let end = start + (count as f32) * spacing + 70.0;
                    (count, spacing, 16.0, 13.0, 24.0, end)
                }
                SkiStyle::Jump => (0, 220.0, 0.0, 0.0, 28.0, 720.0),
                SkiStyle::Freeride => (0, 90.0, 0.0, 0.0, 14.0, 850.0),
            };

        if gate_count > 0 {
            let start_offset = if style == SkiStyle::Slalom {
                75.0
            } else {
                80.0
            };
            let mut course_center = 0.0_f32;
            for i in 0..gate_count {
                let z = start_offset + (i as f32) * gate_spacing;
                let is_red = i % 2 == 0;
                let swing = if is_red { -swing_amp } else { swing_amp };
                course_center = (course_center + (next_rand() - 0.5) * 9.0).clamp(-24.0, 24.0);
                let gate_x = course_center + swing;

                objects.push(WorldObj {
                    x: gate_x - gate_width * 0.5,
                    z,
                    kind: ObjKind::GateLeft {
                        is_red,
                        passed: false,
                    },
                });
                objects.push(WorldObj {
                    x: gate_x + gate_width * 0.5,
                    z,
                    kind: ObjKind::GateRight { is_red },
                });

                let trees_per_band = if style == SkiStyle::Downhill { 4 } else { 6 };
                for _ in 0..trees_per_band {
                    let side = if next_rand() > 0.5 { 1.0 } else { -1.0 };
                    let dist = corridor_half_width + next_rand() * 45.0;
                    objects.push(WorldObj {
                        x: course_center + side * dist,
                        z: z + (next_rand() - 0.5) * gate_spacing,
                        kind: ObjKind::PineTree,
                    });
                }
            }
        } else {
            let tree_count = if style == SkiStyle::Jump { 35 } else { 95 };
            for _ in 0..tree_count {
                let z = 50.0 + next_rand() * (finish_z - 70.0);
                let side = if next_rand() > 0.5 { 1.0 } else { -1.0 };
                let dist = if style == SkiStyle::Jump {
                    22.0 + next_rand() * 45.0
                } else {
                    10.0 + next_rand() * 55.0
                };
                objects.push(WorldObj {
                    x: side * dist,
                    z,
                    kind: ObjKind::PineTree,
                });
            }
        }

        if style == SkiStyle::Jump {
            let mut lip_z = 175.0;
            while lip_z < finish_z - 20.0 {
                for offset in [-12.0, -6.0, 0.0, 6.0, 12.0] {
                    objects.push(WorldObj {
                        x: offset,
                        z: lip_z,
                        kind: ObjKind::JumpLip,
                    });
                }
                lip_z += 220.0;
            }
        }

        let mut temp_game = Self {
            style,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            vx: 0.0,
            vy: 0.0,
            vz: match style {
                SkiStyle::Downhill | SkiStyle::Jump => 26.0,
                _ => 21.0,
            },
            heading: 0.0,
            edge_angle: 0.0,
            tucking: false,
            airborne: false,
            air_time: 0.0,
            last_air_duration: 0.0,
            best_jump_dist: 0.0,
            score: 0,
            landing_feedback: None,
            objects: Vec::new(),
            finish_z,
            elapsed: 0.0,
            penalties: 0,
            total_gates: gate_count,
            next_gate_idx: 0,
            screen_shake: 0.0,
            state: initial_state,
            welcome_snow: WelcomeSnow::new(seed_base ^ 0xA5A5_1337),
            deadzone: cli.deadzone.clamp(0.0, 0.5),
            pitch,
            active_gamepad: None,
        };

        let mut scan_z = 25.0;
        while scan_z < finish_z {
            let h_prev = temp_game.terrain_height(scan_z - 1.0);
            let h_curr = temp_game.terrain_height(scan_z);
            let h_next = temp_game.terrain_height(scan_z + 1.0);
            let concavity = (h_next - h_curr) - (h_curr - h_prev);
            if concavity < -0.012 {
                for offset in [-10.0, -5.0, 0.0, 5.0, 10.0] {
                    objects.push(WorldObj {
                        x: offset + (next_rand() - 0.5) * 2.0,
                        z: scan_z,
                        kind: ObjKind::CrestMarker,
                    });
                }
            }
            scan_z += 3.0;
        }

        for i in 0..240 {
            objects.push(WorldObj {
                x: (next_rand() - 0.5) * 120.0,
                z: (i as f32 / 240.0) * finish_z,
                kind: ObjKind::SnowFlake,
            });
        }

        temp_game.objects = objects;
        temp_game.y = temp_game.terrain_height(0.0);
        temp_game
    }

    pub fn start_run(&mut self, cli: &Cli, style: SkiStyle) {
        let pad = self.active_gamepad.take();
        let mut snow = std::mem::replace(&mut self.welcome_snow, WelcomeSnow::new(1));
        snow.clear_piles();
        *self = Self::new(cli, style, GameState::Racing);
        self.active_gamepad = pad;
        self.welcome_snow = snow;
    }

    pub fn apply_deadzone(&self, raw: f32) -> f32 {
        if raw.abs() < self.deadzone {
            0.0
        } else {
            (raw - raw.signum() * self.deadzone) / (1.0 - self.deadzone)
        }
    }

    pub fn update(&mut self, dt: f32, steer_input: f32, tuck_input: bool) {
        self.elapsed += dt;

        if self.state == GameState::Welcome {
            self.welcome_snow.update(dt, self.elapsed);
            return;
        }

        if self.screen_shake > 0.0 {
            self.screen_shake = (self.screen_shake - dt * 3.0).max(0.0);
        }
        if let Some((_, ref mut timer)) = self.landing_feedback {
            *timer -= dt;
            if *timer <= 0.0 {
                self.landing_feedback = None;
            }
        }

        if !matches!(self.state, GameState::Racing) {
            return;
        }

        self.tucking = tuck_input;

        let target_edge = steer_input.clamp(-1.0, 1.0);
        let edge_response = if self.airborne { 5.0 } else { 10.5 };
        self.edge_angle += (target_edge - self.edge_angle) * (dt * edge_response).min(1.0);

        let (max_speed, tuck_bonus_val, turn_rate) = match self.style {
            SkiStyle::Slalom => (72.0, 12.0, 1.75),
            SkiStyle::Downhill => (92.0, 20.0, 1.45),
            SkiStyle::Jump => (88.0, 18.0, 1.35),
            SkiStyle::Freeride => (80.0, 15.0, 1.70),
        };

        if !self.airborne {
            self.heading += self.edge_angle * turn_rate * dt;
            self.heading = self.heading.clamp(-1.15, 1.15);

            let slope = self.terrain_slope(self.z);
            let steepness_factor = (-slope * 2.6).clamp(0.45, 2.4);
            let gravity_accel = 26.0 * steepness_factor * self.heading.cos();
            let tuck_bonus = if self.tucking { tuck_bonus_val } else { 0.0 };
            let carve_drag = self.edge_angle.powi(2) * 16.0;
            let aero_drag = 0.0065 * self.vz * self.vz;

            self.vz += (gravity_accel + tuck_bonus - carve_drag - aero_drag) * dt;
            self.vz = self.vz.clamp(9.0, max_speed);

            let target_vx = self.heading.sin() * self.vz * 1.15;
            self.vx += (target_vx - self.vx) * (dt * 8.5).min(1.0);
        } else {
            self.heading += self.edge_angle * 0.45 * dt;
            self.heading = self.heading.clamp(-1.15, 1.15);
            let aero_drag = 0.004 * self.vz * self.vz;
            self.vz = (self.vz - aero_drag * dt).clamp(9.0, max_speed + 4.0);
        }

        let prev_z = self.z;
        self.x += self.vx * dt;
        self.z += self.vz * dt;

        let ground_y = self.terrain_height(self.z);
        let slope = self.terrain_slope(self.z);
        let required_ground_vy = slope * self.vz;

        if !self.airborne {
            let expected_y_with_gravity = self.y + self.vy * dt - 0.5 * 19.5 * dt * dt;
            let launch_threshold = if self.style == SkiStyle::Jump {
                20.0
            } else {
                24.0
            };
            if expected_y_with_gravity > ground_y + 0.14 && self.vz > launch_threshold {
                self.airborne = true;
                self.air_time = 0.0;
                let kick = if self.style == SkiStyle::Jump && slope > 0.0 {
                    3.2
                } else {
                    1.2
                };
                self.vy = self.vy.max(required_ground_vy + kick);
            } else {
                self.y = ground_y;
                self.vy = required_ground_vy;
            }
        } else {
            self.air_time += dt;
            let gravity = 19.5;
            self.vy -= gravity * dt;
            self.y += self.vy * dt;

            if self.y <= ground_y {
                self.y = ground_y;
                self.airborne = false;
                self.last_air_duration = self.air_time;
                let jump_dist = self.vz * self.air_time;

                let edge_misalignment = self.edge_angle.abs();
                let vertical_shock = (required_ground_vy - self.vy).max(0.0);

                if self.air_time > 0.25 {
                    if jump_dist > self.best_jump_dist {
                        self.best_jump_dist = jump_dist;
                    }
                    if edge_misalignment > 0.72 && vertical_shock > 10.5 {
                        self.screen_shake = 1.0;
                        self.state = GameState::Crashed("Caught an edge on landing!");
                        return;
                    } else if edge_misalignment > 0.38 || vertical_shock > 9.5 {
                        self.vz *= 0.78;
                        self.screen_shake = 0.65;
                        self.landing_feedback = Some((
                            format!("ROUGH LANDING ({:.1}m) - Speed Lost", jump_dist),
                            1.7,
                        ));
                    } else {
                        let pts = (jump_dist * 10.0) as u32;
                        self.score += pts;
                        self.vz = (self.vz * 1.09).min(max_speed + 2.0);
                        self.landing_feedback = Some((
                            format!("CLEAN STOMP {:.1}m (+{} pts)", jump_dist, pts),
                            1.6,
                        ));
                    }
                }
                self.vy = required_ground_vy;
                self.air_time = 0.0;
            }
        }

        for obj in &mut self.objects {
            if obj.kind == ObjKind::SnowFlake && obj.z < self.z - 2.0 {
                obj.z += 200.0;
                obj.x = self.x + ((obj.z * 13.7).sin()) * 65.0;
            }
        }

        let mut gate_counter = 0;
        for i in 0..self.objects.len() {
            match self.objects[i].kind {
                ObjKind::GateLeft { is_red, passed } => {
                    let left_x = self.objects[i].x;
                    if !passed && prev_z <= self.objects[i].z && self.z >= self.objects[i].z {
                        let right_x = self.objects[i + 1].x;
                        if self.x >= left_x - 0.75 && self.x <= right_x + 0.75 {
                            self.objects[i].kind = ObjKind::GateLeft {
                                is_red,
                                passed: true,
                            };
                            self.score += 100;
                            if !self.airborne
                                && ((self.x - left_x).abs() < 0.7 || (self.x - right_x).abs() < 0.7)
                            {
                                self.vz *= 0.85;
                                self.screen_shake = 0.45;
                            }
                        } else {
                            self.penalties += 1;
                            self.screen_shake = 0.7;
                        }
                        self.next_gate_idx = gate_counter + 1;
                    }
                    gate_counter += 1;
                }
                ObjKind::PineTree => {
                    let dz = self.objects[i].z - self.z;
                    let dx = (self.objects[i].x - self.x).abs();
                    let height_above_ground = self.y - self.terrain_height(self.objects[i].z);
                    if dz > 0.0 && dz < 1.8 && dx < 1.35 && height_above_ground < 3.6 {
                        self.screen_shake = 1.0;
                        self.state = GameState::Crashed("Hit a pine tree!");
                        return;
                    }
                }
                _ => {}
            }
        }

        if self.z >= self.finish_z {
            let final_time = self.elapsed + (self.penalties as f32) * 2.0;
            self.state = GameState::Finished {
                final_time,
                missed: self.penalties,
                score: self.score,
                best_jump: self.best_jump_dist,
            };
        }
    }

    fn render_welcome(&mut self, frame: &mut Frame) {
        let area = frame.area();
        let buf = frame.buffer_mut();
        let w = area.width as i32;
        let h = area.height as i32;

        for row in 0..h {
            let t = row as f32 / h.max(1) as f32;
            let bg = Color::Rgb(
                (14.0 + t * 22.0) as u8,
                (26.0 + t * 48.0) as u8,
                (58.0 + t * 76.0) as u8,
            );
            for col in 0..w {
                set_cell(buf, area, col, row, ' ', Color::Reset, bg);
            }
        }

        let box_w = 62.min((w - 6).max(24));
        let box_h = 15.min((h - 6).max(9));
        let box_x = ((w - box_w) / 2).max(2);
        let box_y = ((h - box_h) / 2).max(3);

        self.welcome_snow.sync_geometry(w, h, box_x, box_y, box_w);

        let panel_bg = Color::Rgb(16, 28, 52);
        let border_fg = Color::Rgb(145, 195, 245);
        for r in box_y..(box_y + box_h) {
            for c in box_x..(box_x + box_w) {
                let is_top = r == box_y;
                let is_bot = r == box_y + box_h - 1;
                let is_left = c == box_x;
                let is_right = c == box_x + box_w - 1;

                if is_top && is_left {
                    set_cell(buf, area, c, r, '╭', border_fg, panel_bg);
                } else if is_top && is_right {
                    set_cell(buf, area, c, r, '╮', border_fg, panel_bg);
                } else if is_bot && is_left {
                    set_cell(buf, area, c, r, '╰', border_fg, panel_bg);
                } else if is_bot && is_right {
                    set_cell(buf, area, c, r, '╯', border_fg, panel_bg);
                } else if is_top || is_bot {
                    set_cell(buf, area, c, r, '─', border_fg, panel_bg);
                } else if is_left || is_right {
                    set_cell(buf, area, c, r, '│', border_fg, panel_bg);
                } else {
                    set_cell(buf, area, c, r, ' ', Color::Reset, panel_bg);
                }
            }
        }

        let title = " ▲ ASCII SKI // ALPINE & JUMP ▲ ";
        let tx = (box_x + (box_w - title.len() as i32) / 2).max(box_x + 1) as u16;
        buf.set_string(
            tx,
            box_y as u16,
            title,
            Style::default()
                .fg(Color::Rgb(255, 215, 90))
                .bg(panel_bg)
                .add_modifier(Modifier::BOLD),
        );

        let styles = [
            (SkiStyle::Slalom, "[1] Slalom"),
            (SkiStyle::Downhill, "[2] Downhill"),
            (SkiStyle::Jump, "[3] Ski Jump"),
            (SkiStyle::Freeride, "[4] Freeride"),
        ];

        let mut tab_x = box_x + 2;
        let tab_y = (box_y + 2) as u16;
        for (st, label) in styles {
            let selected = st == self.style;
            let style_attr = if selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Rgb(120, 255, 165))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
                    .fg(Color::Rgb(190, 215, 240))
                    .bg(panel_bg)
            };
            if tab_x + label.len() as i32 + 1 < box_x + box_w - 1 {
                buf.set_string(tab_x as u16, tab_y, label, style_attr);
                tab_x += label.len() as i32 + 2;
            }
        }

        let desc = self.style.summary();
        let dx = (box_x + 2).max(0) as u16;
        buf.set_string(
            dx,
            (box_y + 4) as u16,
            desc,
            Style::default().fg(Color::Rgb(230, 242, 255)).bg(panel_bg),
        );

        let controls_1 = "Steer: [A/D] or [←/→] or Stick   |   Tuck: [S/↓/Space]";
        let controls_2 = "Switch Style: [1-4] or [M]      |   Clear Snow: [C]";
        let launch_line = ">>> Press [ENTER] or [SPACE] to Drop In  •  [Q] Quit <<<";

        buf.set_string(
            dx,
            (box_y + 7) as u16,
            controls_1,
            Style::default().fg(Color::Rgb(150, 185, 220)).bg(panel_bg),
        );
        buf.set_string(
            dx,
            (box_y + 8) as u16,
            controls_2,
            Style::default().fg(Color::Rgb(150, 185, 220)).bg(panel_bg),
        );

        let lx = (box_x + (box_w - launch_line.len() as i32) / 2).max(box_x + 1) as u16;
        buf.set_string(
            lx,
            (box_y + box_h - 2) as u16,
            launch_line,
            Style::default()
                .fg(Color::Rgb(120, 255, 165))
                .bg(panel_bg)
                .add_modifier(Modifier::BOLD),
        );

        self.welcome_snow.render_piles_and_flakes(buf, area);
    }

    pub fn render(&mut self, frame: &mut Frame) {
        let area = frame.area();
        if area.width < 20 || area.height < 10 {
            return;
        }
        if self.state == GameState::Welcome {
            self.render_welcome(frame);
            return;
        }

        let buf = frame.buffer_mut();
        let w = area.width as i32;
        let h = area.height as i32;

        let shake_y = if self.screen_shake > 0.0 {
            ((self.elapsed * 60.0).sin() * self.screen_shake * 2.0) as i32
        } else {
            0
        };

        let slope_pitch = (self.terrain_slope(self.z) * 10.0) as i32;
        let air_pitch = if self.airborne {
            (self.vy * 0.45) as i32
        } else {
            0
        };
        let tuck_offset = if self.tucking && !self.airborne { -2 } else { 0 };
        let horizon_y = (h / 3 + tuck_offset + shake_y + slope_pitch + air_pitch).clamp(4, h - 5);

        for row in 0..horizon_y {
            let sky_t = row as f32 / horizon_y as f32;
            let sky_col = Color::Rgb(
                (18.0 + sky_t * 35.0) as u8,
                (36.0 + sky_t * 65.0) as u8,
                (82.0 + sky_t * 95.0) as u8,
            );
            for col in 0..w {
                let world_angle = (col as f32 / w as f32 - 0.5) * 1.4 + self.heading * 0.85;
                let ridge = ((world_angle * 4.5).sin() * 2.5
                    + (world_angle * 11.0).cos() * 1.3
                    + (world_angle * 23.0).sin() * 0.6)
                    + (horizon_y as f32 - 4.0);

                if row as f32 >= ridge {
                    let is_peak = (row as f32 - ridge) < 1.6;
                    let c = if is_peak {
                        Color::Rgb(235, 245, 255)
                    } else {
                        Color::Rgb(95, 120, 155)
                    };
                    set_cell(buf, area, col, row, '▲', c, sky_col);
                } else {
                    set_cell(buf, area, col, row, ' ', Color::Reset, sky_col);
                }
            }
        }

        let tilt_slope = -self.edge_angle * 0.05;
        for row in horizon_y..h {
            let depth_t = (row - horizon_y) as f32 / (h - horizon_y).max(1) as f32;
            let base_r = (175.0 + depth_t * 75.0) as u8;
            let base_g = (205.0 + depth_t * 48.0) as u8;
            let base_b = (240.0 + depth_t * 15.0) as u8;

            for col in 0..w {
                let tilt_shift = ((col - w / 2) as f32 * tilt_slope) as i32;
                let effective_row = row + tilt_shift;
                let shade = if effective_row < horizon_y {
                    Color::Rgb(150, 185, 225)
                } else {
                    Color::Rgb(base_r, base_g, base_b)
                };
                set_cell(buf, area, col, row, ' ', Color::Reset, shade);
            }
        }

        let max_draw_dist = 220.0;
        let fov = (w as f32) * 0.68;
        let eye_height = if self.tucking && !self.airborne {
            1.35
        } else {
            1.85
        };
        let eye_y = self.y + eye_height;

        let mut visible: Vec<(f32, &WorldObj)> = self
            .objects
            .iter()
            .filter_map(|o| {
                let dz = o.z - self.z;
                if dz > 1.2 && dz < max_draw_dist {
                    Some((dz, o))
                } else {
                    None
                }
            })
            .collect();

        visible.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

        for (dz, obj) in visible {
            let rel_x = obj.x - self.x;
            let cos_h = self.heading.cos();
            let sin_h = self.heading.sin();
            let cam_x = rel_x * cos_h - dz * sin_h;
            let cam_z = rel_x * sin_h + dz * cos_h;

            if cam_z <= 1.2 {
                continue;
            }

            let obj_y = self.terrain_height(obj.z);
            let rel_drop = (eye_y - obj_y).max(0.15);

            let screen_x = (w as f32 * 0.5) + (cam_x / cam_z) * fov;
            let ground_y =
                (horizon_y as f32) + (rel_drop / cam_z) * ((h - horizon_y) as f32 * 1.15);
            let sx = screen_x as i32;
            let sy = ground_y as i32;

            if sy < horizon_y || sy >= h || sx < -10 || sx >= w + 10 {
                continue;
            }

            let fog = (1.0 - (cam_z / max_draw_dist)).clamp(0.15, 1.0);
            let scale = (14.0 / cam_z).clamp(0.2, 4.5);

            match obj.kind {
                ObjKind::SnowFlake => {
                    let ch = if cam_z < 18.0 { '•' } else { '·' };
                    let c = Color::Rgb(
                        (140.0 * fog + 90.0) as u8,
                        (175.0 * fog + 70.0) as u8,
                        230,
                    );
                    draw_fg(buf, area, sx, sy, ch, c);
                }
                ObjKind::CrestMarker => {
                    let c = Color::Rgb(
                        (120.0 * fog + 95.0) as u8,
                        (165.0 * fog + 75.0) as u8,
                        235,
                    );
                    draw_fg(buf, area, sx, sy, '▔', c);
                }
                ObjKind::JumpLip => {
                    draw_fg(buf, area, sx, sy, '═', Color::Rgb(255, 140, 20));
                }
                ObjKind::GateLeft { is_red, .. } | ObjKind::GateRight { is_red } => {
                    let is_passed = matches!(obj.kind, ObjKind::GateLeft { passed: true, .. });
                    let pole_h = (scale * 3.8).round().max(2.0) as i32;
                    let thickness = if cam_z < 24.0 { 1 } else { 0 };
                    let dim = if is_passed { 0.45 } else { 1.0 };

                    let (r, g, b) = if is_red {
                        (
                            (255.0 * fog * dim) as u8,
                            (40.0 * fog * dim) as u8,
                            (65.0 * fog * dim) as u8,
                        )
                    } else {
                        (
                            (30.0 * fog * dim) as u8,
                            (130.0 * fog * dim) as u8,
                            (255.0 * fog * dim) as u8,
                        )
                    };
                    let col = Color::Rgb(r, g, b);
                    let cap_bg = Color::Rgb(245, 250, 255);

                    for dy in 0..pole_h {
                        for dx in -thickness..=thickness {
                            let ch = if dy == pole_h - 1 { '▀' } else { '█' };
                            draw_fg(buf, area, sx + dx, sy - dy, ch, col);
                        }
                    }

                    if pole_h >= 2 {
                        let is_left = matches!(obj.kind, ObjKind::GateLeft { .. });
                        let flag_dir = if is_left { 1 } else { -1 };
                        let panel_w = if cam_z < 35.0 { 2 } else { 1 };
                        for pw in 1..=panel_w {
                            let panel_ch = if is_left { '►' } else { '◄' };
                            set_cell(
                                buf,
                                area,
                                sx + flag_dir * pw,
                                sy - pole_h + 1,
                                panel_ch,
                                col,
                                cap_bg,
                            );
                        }
                    }
                }
                ObjKind::PineTree => {
                    let tree_h = (scale * 4.5).round().max(1.0) as i32;
                    let green = Color::Rgb(
                        (20.0 * fog + 30.0) as u8,
                        (115.0 * fog + 55.0) as u8,
                        (45.0 * fog + 45.0) as u8,
                    );
                    let trunk =
                        Color::Rgb((95.0 * fog) as u8, (60.0 * fog) as u8, (35.0 * fog) as u8);

                    draw_fg(buf, area, sx, sy, '█', trunk);
                    for tier in 1..=tree_h {
                        let half_w = ((tree_h - tier) / 2).min(4);
                        for dx in -half_w..=half_w {
                            let ch = if dx == 0 { '▲' } else { '♣' };
                            draw_fg(buf, area, sx + dx, sy - tier, ch, green);
                        }
                    }
                }
            }
        }

        let dz_finish = self.finish_z - self.z;
        if dz_finish > 1.5 && dz_finish < max_draw_dist {
            let finish_drop = (eye_y - self.terrain_height(self.finish_z)).max(0.2);
            let fy = (horizon_y as f32
                + (finish_drop / dz_finish) * ((h - horizon_y) as f32 * 1.15))
                as i32;
            if fy >= horizon_y && fy < h {
                for col in 0..w {
                    let ch = if (col / 2) % 2 == 0 { '▀' } else { '▄' };
                    draw_fg(buf, area, col, fy, ch, Color::Rgb(220, 30, 30));
                }
            }
        }

        if !self.airborne && self.edge_angle.abs() > 0.35 && matches!(self.state, GameState::Racing)
        {
            let spray_side = if self.edge_angle > 0.0 { -1 } else { 1 };
            let intensity = ((self.edge_angle.abs() - 0.35) * 18.0) as i32;
            for i in 0..intensity {
                let sx = w / 2 + spray_side * (4 + i * 2);
                let sy = h - 2 - (i % 3);
                draw_fg(buf, area, sx, sy, '░', Color::Rgb(255, 255, 255));
            }
        }

        let tip_offset = (self.edge_angle * 4.0) as i32;
        let air_lift = if self.airborne { 2 } else { 0 };
        let left_ski_x = w / 2 - 5 + tip_offset;
        let right_ski_x = w / 2 + 5 + tip_offset;
        let ski_color = Color::Rgb(255, 110, 20);
        for dy in 0..2 {
            draw_fg(buf, area, left_ski_x, h - 1 - dy - air_lift, '╱', ski_color);
            draw_fg(buf, area, right_ski_x, h - 1 - dy - air_lift, '╲', ski_color);
        }

        let speed_kmh = (self.vz * 2.4) as u32;
        let status_tag = if self.airborne {
            format!("[AIR {:.1}s]", self.air_time)
        } else if self.tucking {
            "[TUCK]".to_string()
        } else {
            String::new()
        };

        let mode_detail = if self.total_gates > 0 {
            format!(
                "GATES: {}/{} | PEN: +{}s",
                self.next_gate_idx.min(self.total_gates),
                self.total_gates,
                self.penalties * 2
            )
        } else {
            format!(
                "PTS: {} | BEST AIR: {:.1}m",
                self.score, self.best_jump_dist
            )
        };

        let hud = format!(
            " [{}] | TIME: {:05.2}s | {} | SPD: {:>3} km/h {} [M: Style | Esc: Menu] ",
            self.style.label(),
            self.elapsed,
            mode_detail,
            speed_kmh,
            status_tag
        );
        buf.set_string(
            1,
            0,
            hud,
            Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(15, 25, 45))
                .add_modifier(Modifier::BOLD),
        );

        if self.airborne && matches!(self.state, GameState::Racing) {
            let level_ok = self.edge_angle.abs() <= 0.35;
            let badge = if level_ok {
                " [ SKIS LEVEL - READY TO LAND ] "
            } else {
                " [ ! LEVEL SKIS BEFORE LANDING ! ] "
            };
            let bx = ((w - badge.len() as i32) / 2).max(0) as u16;
            buf.set_string(
                bx,
                2,
                badge,
                Style::default()
                    .fg(Color::Black)
                    .bg(if level_ok {
                        Color::Rgb(120, 255, 160)
                    } else {
                        Color::Rgb(255, 195, 50)
                    })
                    .add_modifier(Modifier::BOLD),
            );
        } else if let Some((ref msg, _)) = self.landing_feedback {
            let bx = ((w - msg.len() as i32) / 2).max(0) as u16;
            buf.set_string(
                bx,
                2,
                msg,
                Style::default()
                    .fg(Color::White)
                    .bg(Color::Rgb(25, 45, 85))
                    .add_modifier(Modifier::BOLD),
            );
        }

        match self.state {
            GameState::Finished {
                final_time,
                missed,
                score,
                best_jump,
            } => {
                let title = format!(" FINISH! ({}) ", self.style.label());
                let stats = format!(
                    " Time: {:.2}s | Missed: {} | Pts: {} | Best Air: {:.1}m ",
                    final_time, missed, score, best_jump
                );
                let keys = " [R] Restart   [M] Next Style   [Q] Quit ".to_string();

                for (row_offset, msg) in [title, stats, keys].iter().enumerate() {
                    let x = ((w - msg.len() as i32) / 2).max(0) as u16;
                    buf.set_string(
                        x,
                        (h / 2 - 1 + row_offset as i32) as u16,
                        msg,
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Rgb(120, 255, 160))
                            .add_modifier(Modifier::BOLD),
                    );
                }
            }
            GameState::Crashed(reason) => {
                let msg = format!(
                    " WIPEOUT! {} — [R] Restart, [M] Next Style, [Q] Quit ",
                    reason
                );
                let x = ((w - msg.len() as i32) / 2).max(0) as u16;
                buf.set_string(
                    x,
                    (h / 2) as u16,
                    msg,
                    Style::default()
                        .fg(Color::White)
                        .bg(Color::Rgb(210, 35, 35))
                        .add_modifier(Modifier::BOLD),
                );
            }
            GameState::Racing | GameState::Welcome => {}
        }
    }
}

