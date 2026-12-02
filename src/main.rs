mod cli;
mod game;
mod helpers;
mod types;
mod welcome;

use crate::cli::{Cli, SkiStyle};
use clap::Parser;
use crate::game::Game;
use crate::types::GameState;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use gilrs::{Axis, Button, Event as GilrsEvent, Gilrs};
use ratatui::{
    Terminal,
    backend::CrosstermBackend,
};
use std::{
    io::{self, Stdout},
    time::{Duration, Instant},
};

fn setup_terminal() -> io::Result<Terminal<CrosstermBackend<Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    Terminal::new(CrosstermBackend::new(stdout))
}

fn restore_terminal(terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> io::Result<()> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()
}

fn main() -> io::Result<()> {
    let cli = Cli::parse();
    let mut terminal = setup_terminal()?;
    let mut gilrs = Gilrs::new().ok();
    let mut current_style = cli.style;
    let initial_state = if cli.no_menu {
        GameState::Racing
    } else {
        GameState::Welcome
    };
    let mut game = Game::new(&cli, current_style, initial_state);

    let mut last_tick = Instant::now();
    let mut key_steer: f32 = 0.0;
    let mut key_tuck = false;

    loop {
        let now = Instant::now();
        let dt = (now - last_tick).as_secs_f32().min(0.05);
        last_tick = now;

        while event::poll(Duration::from_millis(0))? {
            if let Event::Key(key) = event::read()? {
                if game.state == GameState::Welcome {
                    if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) {
                        match key.code {
                            KeyCode::Char('q') => {
                                restore_terminal(&mut terminal)?;
                                return Ok(());
                            }
                            KeyCode::Enter | KeyCode::Char(' ') => {
                                key_steer = 0.0;
                                key_tuck = false;
                                game.start_run(&cli, current_style);
                            }
                            KeyCode::Char('c') => {
                                game.welcome_snow.clear_piles();
                            }
                            KeyCode::Char('m') | KeyCode::Right | KeyCode::Char('d') => {
                                current_style = current_style.next();
                                game.style = current_style;
                            }
                            KeyCode::Left | KeyCode::Char('a') => {
                                current_style = current_style.prev();
                                game.style = current_style;
                            }
                            KeyCode::Char('1') => {
                                current_style = SkiStyle::Slalom;
                                game.style = current_style;
                            }
                            KeyCode::Char('2') => {
                                current_style = SkiStyle::Downhill;
                                game.style = current_style;
                            }
                            KeyCode::Char('3') => {
                                current_style = SkiStyle::Jump;
                                game.style = current_style;
                            }
                            KeyCode::Char('4') => {
                                current_style = SkiStyle::Freeride;
                                game.style = current_style;
                            }
                            _ => {}
                        }
                    }
                    continue;
                }

                match key.kind {
                    KeyEventKind::Press | KeyEventKind::Repeat => match key.code {
                        KeyCode::Char('q') => {
                            restore_terminal(&mut terminal)?;
                            return Ok(());
                        }
                        KeyCode::Esc => {
                            key_steer = 0.0;
                            key_tuck = false;
                            game = Game::new(&cli, current_style, GameState::Welcome);
                        }
                        KeyCode::Char('r') => {
                            key_steer = 0.0;
                            key_tuck = false;
                            game.start_run(&cli, current_style);
                        }
                        KeyCode::Char('m') => {
                            current_style = current_style.next();
                            game.start_run(&cli, current_style);
                        }
                        KeyCode::Char('1') => {
                            current_style = SkiStyle::Slalom;
                            game.start_run(&cli, current_style);
                        }
                        KeyCode::Char('2') => {
                            current_style = SkiStyle::Downhill;
                            game.start_run(&cli, current_style);
                        }
                        KeyCode::Char('3') => {
                            current_style = SkiStyle::Jump;
                            game.start_run(&cli, current_style);
                        }
                        KeyCode::Char('4') => {
                            current_style = SkiStyle::Freeride;
                            game.start_run(&cli, current_style);
                        }
                        KeyCode::Left | KeyCode::Char('a') => key_steer = -0.85,
                        KeyCode::Right | KeyCode::Char('d') => key_steer = 0.85,
                        KeyCode::Down | KeyCode::Char('s') | KeyCode::Char(' ') => key_tuck = true,
                        _ => {}
                    },
                    KeyEventKind::Release => match key.code {
                        KeyCode::Left | KeyCode::Char('a') | KeyCode::Right | KeyCode::Char('d') => {
                            key_steer = 0.0
                        }
                        KeyCode::Down | KeyCode::Char('s') | KeyCode::Char(' ') => key_tuck = false,
                        _ => {}
                    },
                }
            }
        }

        let mut pad_steer = 0.0;
        let mut pad_tuck = false;
        if let Some(ref mut g) = gilrs {
            while let Some(GilrsEvent { id, .. }) = g.next_event() {
                game.active_gamepad = Some(id);
            }
            if let Some(id) = game.active_gamepad {
                let gp = g.gamepad(id);
                if gp.is_connected() {
                    let raw_x = gp.value(Axis::LeftStickX);
                    pad_steer = game.apply_deadzone(raw_x);
                    pad_tuck = gp.is_pressed(Button::RightTrigger2)
                        || gp.is_pressed(Button::South);
                    if gp.is_pressed(Button::Start) {
                        game.start_run(&cli, current_style);
                    }
                }
            }
        }

        let steer = if pad_steer.abs() > 0.0 {
            pad_steer
        } else {
            key_steer
        };
        let tuck = pad_tuck || key_tuck;

        game.update(dt, steer, tuck);
        terminal.draw(|f| game.render(f))?;

        let frame_time = now.elapsed();
        if frame_time < Duration::from_millis(16) {
            std::thread::sleep(Duration::from_millis(16) - frame_time);
        }
    }
}