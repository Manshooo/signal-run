use engine_app::core::glam::{Mat4, Quat, Vec3};
use engine_app::ecs::{Commands, Entity, World};
use engine_app::scene::{Camera, MeshKey, Renderable, Transform};

use crate::game::{Mode, Run};
use crate::level::SceneVisuals;

const FOV: f32 = 0.74;
const INK: Vec3 = Vec3::new(0.018, 0.033, 0.064);
const STEEL: Vec3 = Vec3::new(0.052, 0.11, 0.17);
const CYAN: Vec3 = Vec3::new(0.02, 0.74, 0.85);
const GOLD: Vec3 = Vec3::new(1.0, 0.42, 0.035);
const GREEN: Vec3 = Vec3::new(0.09, 0.85, 0.29);

pub struct Visuals {
    camera: Entity,
    target: Vec3,
    scene: SceneVisuals,
    cube: MeshKey,
    hud: Entity,
    slots: Vec<Entity>,
    badge: Entity,
    badge_marks: [Entity; 2],
}

impl Visuals {
    pub fn spawn(world: &mut World, cube: MeshKey, scene: SceneVisuals, run: &Run) -> Self {
        let target = camera_target(run);
        let camera = world.spawn_empty();
        world
            .insert(
                camera,
                Camera {
                    vertical_fov: FOV,
                    ..Camera::default()
                },
            )
            .unwrap();

        let slots = scene.coins.iter().map(|_| world.spawn_empty()).collect();
        let mut visuals = Self {
            camera,
            target,
            scene,
            cube,
            hud: world.spawn_empty(),
            slots,
            badge: world.spawn_empty(),
            badge_marks: std::array::from_fn(|_| world.spawn_empty()),
        };
        let mut commands = Commands::default();
        visuals.update(world, &mut commands, run, 0.0);
        commands.apply(world);
        visuals
    }

    pub fn update(&mut self, world: &World, commands: &mut Commands, run: &Run, dt: f32) {
        let target = camera_target(run);
        if self.target.distance_squared(target) > 36.0 {
            self.target = target;
        } else {
            self.target = self.target.lerp(target, 1.0 - (-6.0 * dt).exp());
        }
        let camera = camera_pose(self.target);
        commands.insert(self.camera, camera);

        let tilt = Quat::from_rotation_z(-run.velocity.x * 0.028);
        for &(entity, part) in &self.scene.robot {
            commands.insert(
                entity,
                Transform {
                    translation: run.feet
                        + Vec3::Y * 0.45
                        + tilt * (part.translation - Vec3::Y * 0.45),
                    rotation: tilt,
                    ..part
                },
            );
        }

        for (index, (coin, &collected)) in self.scene.coins.iter().zip(&run.collected).enumerate() {
            if collected {
                if world.get::<Renderable>(coin.entity).is_some() {
                    commands.remove::<Renderable>(coin.entity);
                }
                continue;
            }
            let phase = run.time * 2.8 + index as f32;
            commands.insert(
                coin.entity,
                Transform {
                    translation: coin.transform.translation + Vec3::Y * (phase.sin() * 0.11),
                    rotation: Quat::from_rotation_y(phase)
                        * Quat::from_rotation_z(std::f32::consts::FRAC_PI_4),
                    ..coin.transform
                },
            );
            if world.get::<Renderable>(coin.entity).is_none() {
                commands.insert(coin.entity, coin.renderable);
            }
        }

        for (light, active) in [
            (&self.scene.checkpoint_light, run.checkpoint),
            (&self.scene.finish_light, run.has_all_coins()),
        ] {
            commands.insert(
                light.entity,
                Renderable {
                    color: if active {
                        GREEN.extend(1.0).to_array()
                    } else {
                        light.idle.color
                    },
                    ..light.idle
                },
            );
        }
        self.update_hud(world, commands, run, camera);
    }

    fn update_hud(&self, world: &World, commands: &mut Commands, run: &Run, camera: Transform) {
        let mut draw = |entity, offset, size, angle, color| {
            commands.insert(
                entity,
                Transform {
                    translation: camera.translation + camera.rotation * offset,
                    scale: size,
                    rotation: camera.rotation * Quat::from_rotation_z(angle),
                },
            );
            set_tint(commands, entity, self.cube, color);
        };
        let slot_count = self.slots.len() as f32;
        if slot_count > 0.0 {
            let spacing = (0.425 / slot_count).min(0.085);
            let width = slot_count * spacing + 0.065;
            draw(
                self.hud,
                Vec3::new(0.0, 0.49, -1.60),
                Vec3::new(width, 0.115, 0.02),
                0.0,
                INK,
            );
            for (index, &entity) in self.slots.iter().enumerate() {
                draw(
                    entity,
                    Vec3::new(
                        (index as f32 - (slot_count - 1.0) * 0.5) * spacing,
                        0.486,
                        -1.58,
                    ),
                    Vec3::new(spacing * 0.47, spacing * 0.47, 0.012),
                    std::f32::consts::FRAC_PI_4,
                    if run.collected[index] { GOLD } else { STEEL },
                );
            }
        }

        if run.mode == Mode::Playing {
            for entity in [self.badge, self.badge_marks[0], self.badge_marks[1]] {
                if world.get::<Renderable>(entity).is_some() {
                    commands.remove::<Renderable>(entity);
                }
            }
            return;
        }
        draw(
            self.badge,
            Vec3::new(0.0, 0.0, -1.60),
            Vec3::new(0.47, 0.38, 0.02),
            0.0,
            INK,
        );
        let marks = if run.mode == Mode::Paused {
            [
                (
                    Vec3::new(-0.062, 0.0, -1.58),
                    Vec3::new(0.049, 0.19, 0.012),
                    0.0,
                    CYAN,
                ),
                (
                    Vec3::new(0.062, 0.0, -1.58),
                    Vec3::new(0.049, 0.19, 0.012),
                    0.0,
                    CYAN,
                ),
            ]
        } else {
            [
                (
                    Vec3::new(-0.055, -0.034, -1.58),
                    Vec3::new(0.104, 0.043, 0.012),
                    -0.79,
                    GREEN,
                ),
                (
                    Vec3::new(0.046, 0.010, -1.58),
                    Vec3::new(0.204, 0.043, 0.012),
                    0.79,
                    GREEN,
                ),
            ]
        };
        for (entity, (offset, size, angle, color)) in self.badge_marks.into_iter().zip(marks) {
            draw(entity, offset, size, angle, color);
        }
    }
}

fn camera_target(run: &Run) -> Vec3 {
    Vec3::new(
        run.feet.x + 1.95,
        run.feet.y.max(-0.8) + 0.90,
        run.feet.z * 0.65,
    )
}

fn camera_pose(target: Vec3) -> Transform {
    let eye = target + Vec3::new(0.70, 5.0, 11.8);
    let (_, rotation, translation) = Mat4::look_at_rh(eye, target, Vec3::Y)
        .inverse()
        .to_scale_rotation_translation();
    Transform {
        translation,
        rotation,
        ..Transform::default()
    }
}

fn set_tint(commands: &mut Commands, entity: Entity, mesh: MeshKey, color: Vec3) {
    commands.insert(
        entity,
        Renderable {
            mesh,
            color: color.extend(1.0).to_array(),
        },
    );
}
