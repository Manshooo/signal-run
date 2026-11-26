use std::error::Error;
use std::io;

use engine_app::core::glam::{Vec2, Vec3};
use engine_app::ecs::{Entity, World};
use engine_app::scene::{MeshKey, Renderable, Transform};
use engine_scene::CompiledScene;

use crate::scene_data::{Role, SceneNode};

const SCENE: &str = include_str!(concat!(env!("OUT_DIR"), "/signal-run.compiled.ron"));

#[derive(Clone, Copy)]
pub struct Platform {
    pub center: Vec3,
    pub size: Vec2,
}

impl Platform {
    pub fn supports(self, feet: Vec3, margin: f32) -> bool {
        (feet.x - self.center.x).abs() < self.size.x * 0.5 + margin
            && (feet.z - self.center.z).abs() < self.size.y * 0.5 + margin
    }
}

pub struct Level {
    pub platforms: Vec<Platform>,
    pub spawn: Vec3,
    pub checkpoint: Vec3,
    pub checkpoint_platform: usize,
    pub finish: Vec3,
    pub coins: Vec<Vec3>,
    pub fall_height: f32,
}

pub struct Light {
    pub entity: Entity,
    pub idle: Renderable,
}

pub struct Coin {
    pub entity: Entity,
    pub transform: Transform,
    pub renderable: Renderable,
}

pub struct SceneVisuals {
    pub robot: Vec<(Entity, Transform)>,
    pub coins: Vec<Coin>,
    pub checkpoint_light: Light,
    pub finish_light: Light,
}

pub fn load(
    cube_mesh: MeshKey,
    coin_mesh: MeshKey,
) -> Result<(World, Level, SceneVisuals), Box<dyn Error>> {
    let scene: CompiledScene<SceneNode> = ron::from_str(SCENE)?;
    let mut platforms = Vec::new();
    let mut spawn = None;
    let mut checkpoint = None;
    let mut finish = None;
    let mut robot = Vec::new();
    let mut coins = Vec::new();
    let mut checkpoint_light = None;
    let mut finish_light = None;

    let world = scene.instantiate(|world, entity, node, _| {
        let transform = Transform {
            translation: Vec3::from_array(node.translation),
            scale: Vec3::from_array(node.scale),
            ..Transform::default()
        };
        world
            .insert(entity, transform)
            .expect("scene entity exists");
        let renderable = node.color.map(|color| Renderable {
            mesh: if node.role == Role::Coin {
                coin_mesh
            } else {
                cube_mesh
            },
            color: [color[0], color[1], color[2], 1.0],
        });
        if let Some(renderable) = renderable {
            world
                .insert(entity, renderable)
                .expect("scene entity exists");
        }
        let appearance = || renderable.ok_or_else(|| io::Error::other("node must specify a color"));
        match node.role {
            Role::Decor => {}
            Role::Platform => platforms.push(Platform {
                center: transform.translation,
                size: Vec2::new(transform.scale.x, transform.scale.z),
            }),
            Role::Spawn => set_once(&mut spawn, transform.translation, "spawn")?,
            Role::Checkpoint => set_once(&mut checkpoint, transform.translation, "checkpoint")?,
            Role::Finish => set_once(&mut finish, transform.translation, "finish")?,
            Role::RobotPart => {
                appearance()?;
                robot.push((entity, transform));
            }
            Role::Coin => coins.push(Coin {
                entity,
                transform,
                renderable: appearance()?,
            }),
            Role::CheckpointLight => set_once(
                &mut checkpoint_light,
                Light {
                    entity,
                    idle: appearance()?,
                },
                "checkpoint light",
            )?,
            Role::FinishLight => set_once(
                &mut finish_light,
                Light {
                    entity,
                    idle: appearance()?,
                },
                "finish light",
            )?,
        }
        Ok::<(), io::Error>(())
    })?;

    let mut spawn = required(spawn, "spawn")?;
    let mut checkpoint = required(checkpoint, "checkpoint")?;
    let mut finish = required(finish, "finish")?;
    if robot.is_empty() {
        return Err("scene needs a renderable robot part".into());
    }
    platforms.sort_by(|a, b| a.center.x.total_cmp(&b.center.x));
    let platform_at = |label, point: Vec3| {
        platforms
            .iter()
            .position(|platform| {
                (platform.center.y - point.y).abs() < 0.001 && platform.supports(point, 0.0)
            })
            .ok_or_else(|| io::Error::other(format!("{label} must sit on a platform")))
    };
    let spawn_platform = platform_at("spawn", spawn)?;
    let checkpoint_platform = platform_at("checkpoint", checkpoint)?;
    let finish_platform = platform_at("finish", finish)?;
    spawn.y = platforms[spawn_platform].center.y;
    checkpoint.y = platforms[checkpoint_platform].center.y;
    finish.y = platforms[finish_platform].center.y;
    let fall_height = platforms
        .iter()
        .map(|platform| platform.center.y)
        .fold(f32::INFINITY, f32::min)
        - 5.5;

    for (_, transform) in &mut robot {
        // Animation consumes the authored offsets relative to the spawn anchor.
        transform.translation -= spawn;
    }
    let level = Level {
        platforms,
        spawn,
        checkpoint,
        checkpoint_platform,
        finish,
        coins: coins
            .iter()
            .map(|coin| coin.transform.translation)
            .collect(),
        fall_height,
    };
    let visuals = SceneVisuals {
        robot,
        coins,
        checkpoint_light: required(checkpoint_light, "checkpoint light")?,
        finish_light: required(finish_light, "finish light")?,
    };
    Ok((world, level, visuals))
}

fn set_once<T>(slot: &mut Option<T>, value: T, name: &str) -> io::Result<()> {
    if slot.replace(value).is_some() {
        return Err(io::Error::other(format!("scene has more than one {name}")));
    }
    Ok(())
}

fn required<T>(slot: Option<T>, name: &str) -> io::Result<T> {
    slot.ok_or_else(|| io::Error::other(format!("scene requires a {name}")))
}
