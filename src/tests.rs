use std::time::Duration;

use engine_app::Simulation;
use engine_app::core::glam::Vec3;
use engine_app::platform::{
    Commands, Input, InputEvent, InputTimestamp, KeyCode, PhysicalKey, WindowDesc, WindowId,
};
use engine_app::scene::{Renderable, Transform};

use crate::Game;
use crate::game::{Mode, Run};
use crate::level::Level;

const STEP: Duration = Duration::from_nanos(16_666_667);

struct Harness {
    sim: Simulation,
    window: WindowId,
    movement: [bool; 4],
}

impl Harness {
    fn new() -> Self {
        let (app, _) = super::game_app().unwrap();
        let mut windows = Vec::new();
        Commands::default().create_windows(&[WindowDesc::new("test")], &mut windows);
        Self {
            sim: app.into_simulation(),
            window: windows[0],
            movement: [false; 4],
        }
    }

    fn run(&self) -> &Run {
        &self.sim.resources().get::<Game>().unwrap().run
    }

    fn level(&self) -> &Level {
        &self.sim.resources().get::<Game>().unwrap().level
    }

    fn key(&mut self, key: KeyCode, pressed: bool) {
        self.sim.queue_input([InputEvent {
            window: self.window,
            timestamp: InputTimestamp::Received(Duration::ZERO),
            input: Input::Key {
                key: PhysicalKey::Code(key),
                pressed,
                repeat: false,
            },
        }]);
    }

    fn move_keys(&mut self, movement: [bool; 4]) {
        for (index, key) in [KeyCode::KeyA, KeyCode::KeyD, KeyCode::KeyW, KeyCode::KeyS]
            .into_iter()
            .enumerate()
        {
            if movement[index] != self.movement[index] {
                self.key(key, movement[index]);
            }
        }
        self.movement = movement;
    }

    fn steer(&mut self, target: Vec3) {
        let run = self.run();
        let offset = target - run.feet - run.velocity * 0.10;
        self.move_keys([
            offset.x < -0.17,
            offset.x > 0.17,
            offset.z < -0.17,
            offset.z > 0.17,
        ]);
    }

    fn step(&mut self) {
        assert_eq!(self.sim.advance(STEP), 1);
    }

    fn cross_to(&mut self, destination: usize) {
        let from = self.level().platforms[destination - 1];
        let to = self.level().platforms[destination];
        let launch = from.center + Vec3::X * (from.size.x * 0.5 - 0.47);
        for _ in 0..100 {
            if self.run().feet.x >= launch.x - 0.28 {
                break;
            }
            self.steer(launch + Vec3::X * 0.6);
            self.step();
        }
        assert!(self.run().feet.x >= launch.x - 0.28);
        self.key(KeyCode::Space, true);
        self.steer(to.center);
        self.step();
        self.key(KeyCode::Space, false);
        for _ in 0..90 {
            self.steer(to.center);
            self.step();
            if self.run().feet.distance_squared(to.center) < 0.35_f32.powi(2) {
                return;
            }
        }
        panic!("platform {destination} was missed at {:?}", self.run().feet);
    }
}

#[test]
fn keyboard_route_collects_every_coin_and_finishes() {
    let mut game = Harness::new();
    for destination in 1..game.level().platforms.len() {
        game.cross_to(destination);
    }
    assert!(game.run().has_all_coins());
    assert!(game.run().checkpoint);
    for _ in 0..60 {
        game.steer(game.level().finish);
        game.step();
    }
    assert!(game.run().mode == Mode::Finished);
}

#[test]
fn falls_preserve_checkpoint_and_coins_until_manual_restart() {
    let mut game = Harness::new();
    for destination in 1..=game.level().checkpoint_platform {
        game.cross_to(destination);
    }
    let collected = game.run().collected.clone();
    let checkpoint = game.level().checkpoint;
    game.move_keys([false, false, false, true]);
    for _ in 0..150 {
        game.step();
        if game.run().feet == checkpoint && game.run().velocity == Vec3::ZERO {
            break;
        }
    }
    assert_eq!(game.run().feet, checkpoint);
    assert_eq!(game.run().collected, collected);
    game.key(KeyCode::KeyR, true);
    game.step();
    assert_eq!(game.run().feet, game.level().spawn);
    assert!(!game.run().checkpoint);
    assert!(game.run().collected.iter().all(|&coin| !coin));
}

#[test]
fn pause_freezes_a_jump_and_resumes_it() {
    let mut game = Harness::new();
    game.key(KeyCode::Space, true);
    game.step();
    let airborne = game.run().feet;
    assert!(airborne.y > game.level().spawn.y);
    game.key(KeyCode::Escape, true);
    for _ in 0..30 {
        game.step();
    }
    assert!(game.run().mode == Mode::Paused);
    assert_eq!(game.run().feet, airborne);
    game.key(KeyCode::Escape, false);
    game.key(KeyCode::Escape, true);
    game.step();
    game.step();
    assert!(game.run().mode == Mode::Playing);
    assert!(game.run().feet.y > airborne.y);
}

#[test]
fn prefab_decks_match_the_authored_collision_surfaces() {
    let game = Harness::new();
    for platform in &game.level().platforms {
        let mut same_surface = 0;
        game.sim
            .world()
            .query::<(&Transform, &Renderable)>()
            .for_each(|_, (transform, _)| {
                let visible_top = transform.translation + Vec3::Y * (transform.scale.y * 0.5);
                if visible_top.distance_squared(platform.center) < 0.000_001
                    && transform.scale.x == platform.size.x
                    && transform.scale.z == platform.size.y
                {
                    same_surface += 1;
                }
            });
        assert_eq!(same_surface, 1, "platform at {:?}", platform.center);
    }
}
