#[derive(Clone, Copy, PartialEq)]
pub enum ObjKind {
    GateLeft { is_red: bool, passed: bool },
    GateRight { is_red: bool },
    PineTree,
    SnowFlake,
    CrestMarker,
    JumpLip,
}

pub struct WorldObj {
    pub x: f32,
    pub z: f32,
    pub kind: ObjKind,
}

#[derive(Clone, PartialEq)]
pub enum GameState {
    Welcome,
    Racing,
    Finished {
        final_time: f32,
        missed: usize,
        score: u32,
        best_jump: f32,
    },
    Crashed(&'static str),
}

