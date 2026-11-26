use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub enum Role {
    #[default]
    Decor,
    Platform,
    Spawn,
    RobotPart,
    Coin,
    Checkpoint,
    CheckpointLight,
    Finish,
    FinishLight,
}

#[derive(Deserialize, Serialize)]
pub struct SceneNode {
    pub role: Role,
    pub translation: [f32; 3],
    pub scale: [f32; 3],
    pub color: Option<[f32; 3]>,
}
