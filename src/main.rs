#![forbid(unsafe_code)]

mod game;
mod level;
mod scene_data;
mod visuals;

use std::error::Error;

use engine_app::App;
use engine_app::core::glam::Vec3;
use engine_app::platform::WindowDesc;
use engine_app::scene::{DirectionalLight, HemisphereLight, Mesh, MeshRegistry, PbrMaterial};

use game::{Controls, Run};
use level::Level;
use visuals::Visuals;

struct Game {
    level: Level,
    run: Run,
}

fn game_app() -> Result<(App, MeshRegistry), Box<dyn Error>> {
    let mut app = App::new()
        .with_window(
            WindowDesc::new(
                "Signal Run  |  WASD / Arrows: Move  |  Space: Jump  |  Esc: Pause  |  R: Restart",
            )
            .with_size(1120, 680),
        )
        .with_hemisphere_light(
            HemisphereLight::new(Vec3::new(0.43, 0.52, 0.67), Vec3::new(0.11, 0.17, 0.25)).unwrap(),
        )
        .with_directional_light(DirectionalLight::new(Vec3::new(-0.55, 1.0, 0.75), 2.5).unwrap());
    let mut meshes = MeshRegistry::default();
    let cube = meshes.insert(Mesh::cube().with_pbr_material(PbrMaterial::new(0.15, 0.65)));
    let coin = meshes.insert(Mesh::cube().with_pbr_material(PbrMaterial::new(0.35, 0.32)));
    let (world, level, scene) = level::load(cube, coin)?;
    *app.world_mut() = world;
    let run = Run::new(&level);
    let mut controls = Controls::default();
    let mut visuals = Visuals::spawn(app.world_mut(), cube, scene, &run);
    app.insert_resource(Game { level, run });
    app.add_system(move |world, commands, step, _| {
        controls.read(step.input());
        let dt = step.delta().as_secs_f32();
        let game = step.resources_mut().get_mut::<Game>().unwrap();
        game.run.update(&game.level, &controls, dt);
        visuals.update(world, commands, &game.run, dt);
    });
    Ok((app, meshes))
}

fn main() -> Result<(), Box<dyn Error>> {
    engine_app::core::init_logging();
    let (app, meshes) = game_app()?;
    app.run_scene(meshes, [0.018, 0.033, 0.066, 1.0])?;
    Ok(())
}

#[cfg(test)]
mod tests;
