use clap::{Parser, ValueEnum};

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkiStyle {
    Slalom,
    Downhill,
    Jump,
    Freeride,
}

impl SkiStyle {
    pub fn label(self) -> &'static str {
        match self {
            SkiStyle::Slalom => "SLALOM",
            SkiStyle::Downhill => "DOWNHILL",
            SkiStyle::Jump => "SKI JUMP",
            SkiStyle::Freeride => "FREERIDE",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            SkiStyle::Slalom => "Wide 2x-spaced gates with crisp carving rhythm",
            SkiStyle::Downhill => "High-speed tucking, big rollers, and wide corridor gates",
            SkiStyle::Jump => "Launch ramps & steep landing transitions for big air",
            SkiStyle::Freeride => "Open-mountain rollers, trees, and stomp combos",
        }
    }

    pub fn next(self) -> Self {
        match self {
            SkiStyle::Slalom => SkiStyle::Downhill,
            SkiStyle::Downhill => SkiStyle::Jump,
            SkiStyle::Jump => SkiStyle::Freeride,
            SkiStyle::Freeride => SkiStyle::Slalom,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            SkiStyle::Slalom => SkiStyle::Freeride,
            SkiStyle::Downhill => SkiStyle::Slalom,
            SkiStyle::Jump => SkiStyle::Downhill,
            SkiStyle::Freeride => SkiStyle::Jump,
        }
    }
}

#[derive(Parser, Debug)]
#[command(name = "ascii_ski", about = "First-person terminal alpine skiing")]
pub struct Cli {
    /// Number of gates on gate-based courses
    #[arg(short, long, default_value_t = 25)]
    pub gates: usize,

    /// Analog stick deadzone (0.0 to 0.5)
    #[arg(short, long, default_value_t = 0.12)]
    pub deadzone: f32,

    /// Base difficulty / steepness multiplier
    #[arg(short, long, default_value_t = 1.0)]
    pub pitch: f32,

    /// Ski discipline / style
    #[arg(short, long, value_enum, default_value_t = SkiStyle::Slalom)]
    pub style: SkiStyle,

    /// Skip the welcome screen and launch straight into a run
    #[arg(long, default_value_t = false)]
    pub no_menu: bool,
}
