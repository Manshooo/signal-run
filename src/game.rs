use engine_app::core::glam::{Vec2, Vec3};
use engine_app::platform::{Input, InputEvent, KeyCode, PhysicalKey};

use crate::level::Level;

const SPEED: f32 = 7.0;
const JUMP_SPEED: f32 = 8.8;
const GRAVITY: f32 = 20.0;
const FOOT_RADIUS: f32 = 0.30;
const JUMP_GRACE: f32 = 0.10;

#[derive(Default)]
pub struct Controls {
    held: Vec<KeyCode>,
    pub jump: bool,
    pub pause: bool,
    pub restart: bool,
}

impl Controls {
    pub fn read(&mut self, events: &[InputEvent]) {
        self.jump = false;
        self.pause = false;
        self.restart = false;
        for event in events {
            let Input::Key {
                key: PhysicalKey::Code(key),
                pressed,
                repeat,
            } = event.input
            else {
                continue;
            };
            match key {
                KeyCode::KeyA
                | KeyCode::KeyD
                | KeyCode::KeyW
                | KeyCode::KeyS
                | KeyCode::ArrowLeft
                | KeyCode::ArrowRight
                | KeyCode::ArrowUp
                | KeyCode::ArrowDown => {
                    if pressed && !self.held.contains(&key) {
                        self.held.push(key);
                    } else if !pressed {
                        self.held.retain(|held| *held != key);
                    }
                }
                KeyCode::Space if pressed && !repeat => self.jump = true,
                KeyCode::Escape if pressed && !repeat => self.pause = !self.pause,
                KeyCode::KeyR if pressed && !repeat => self.restart = true,
                _ => {}
            }
        }
    }

    pub fn movement(&self) -> Vec2 {
        let active = |letter, arrow| self.held.contains(&letter) || self.held.contains(&arrow);
        let right = active(KeyCode::KeyD, KeyCode::ArrowRight);
        let left = active(KeyCode::KeyA, KeyCode::ArrowLeft);
        let near = active(KeyCode::KeyS, KeyCode::ArrowDown);
        let far = active(KeyCode::KeyW, KeyCode::ArrowUp);
        Vec2::new(
            f32::from(i8::from(right) - i8::from(left)),
            f32::from(i8::from(near) - i8::from(far)),
        )
        .clamp_length_max(1.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Playing,
    Paused,
    Finished,
}

pub struct Run {
    pub feet: Vec3,
    pub mode: Mode,
    pub collected: Vec<bool>,
    pub checkpoint: bool,
    pub time: f32,
    pub velocity: Vec3,
    grounded: bool,
    coyote_time: f32,
    jump_buffer: f32,
}

impl Run {
    pub fn new(level: &Level) -> Self {
        Self {
            feet: level.spawn,
            mode: Mode::Playing,
            collected: vec![false; level.coins.len()],
            checkpoint: false,
            time: 0.0,
            velocity: Vec3::ZERO,
            grounded: true,
            coyote_time: JUMP_GRACE,
            jump_buffer: 0.0,
        }
    }
    pub fn update(&mut self, level: &Level, controls: &Controls, dt: f32) {
        if controls.restart {
            *self = Self::new(level);
            return;
        }
        if controls.pause {
            self.mode = match self.mode {
                Mode::Playing => Mode::Paused,
                Mode::Paused => Mode::Playing,
                Mode::Finished => Mode::Finished,
            };
            return;
        }
        if self.mode == Mode::Playing {
            self.advance(level, controls.movement(), controls.jump, dt);
        }
    }

    pub fn has_all_coins(&self) -> bool {
        self.collected.iter().all(|&collected| collected)
    }

    fn advance(&mut self, level: &Level, direction: Vec2, jump: bool, dt: f32) {
        self.time += dt;
        self.coyote_time = if self.grounded {
            JUMP_GRACE
        } else {
            (self.coyote_time - dt).max(0.0)
        };
        self.jump_buffer = if jump {
            JUMP_GRACE
        } else {
            (self.jump_buffer - dt).max(0.0)
        };
        if self.coyote_time > 0.0 && self.jump_buffer > 0.0 {
            self.velocity.y = JUMP_SPEED;
            self.coyote_time = 0.0;
            self.jump_buffer = 0.0;
        }

        let target = direction * SPEED;
        let current = Vec2::new(self.velocity.x, self.velocity.z);
        let acceleration = if self.grounded { 52.0 } else { 32.0 };
        let horizontal = current + (target - current).clamp_length_max(acceleration * dt);
        self.velocity = Vec3::new(horizontal.x, self.velocity.y - GRAVITY * dt, horizontal.y);
        let next = self.feet + self.velocity * dt;
        self.grounded = false;

        // Platforms are one-way. Find the first top crossed on the downward sweep.
        let landing = level
            .platforms
            .iter()
            .enumerate()
            .filter(|(_, platform)| {
                let top = platform.center.y;
                next.y < self.feet.y
                    && (next.y..=self.feet.y).contains(&top)
                    && platform.supports(
                        self.feet
                            .lerp(next, (self.feet.y - top) / (self.feet.y - next.y)),
                        FOOT_RADIUS,
                    )
                    && platform.supports(next, FOOT_RADIUS)
            })
            .max_by(|(_, a), (_, b)| a.center.y.total_cmp(&b.center.y));
        self.feet = next;
        if let Some((index, platform)) = landing {
            self.feet.y = platform.center.y;
            self.velocity.y = 0.0;
            self.grounded = true;
            if index == level.checkpoint_platform {
                self.checkpoint = true;
            }
        }

        if self.feet.y < level.fall_height {
            self.feet = if self.checkpoint {
                level.checkpoint
            } else {
                level.spawn
            };
            self.velocity = Vec3::ZERO;
            self.grounded = true;
            self.jump_buffer = 0.0;
            return;
        }

        let center = self.feet + Vec3::Y * 0.53;
        for (collected, &coin) in self.collected.iter_mut().zip(&level.coins) {
            if center.distance_squared(coin) < 0.85_f32.powi(2) {
                *collected = true;
            }
        }
        if self.grounded
            && self.feet.distance_squared(level.finish) < 1.15_f32.powi(2)
            && self.has_all_coins()
        {
            self.mode = Mode::Finished;
        }
    }
}
