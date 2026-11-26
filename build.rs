use std::collections::BTreeMap;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use engine_core::glam::Vec3;
use engine_core::{Reflect, TypeRegistry};
use engine_scene::{ObjectId, SceneTypeName, Truth, TruthObject, register_prefabs};
use serde::de::DeserializeOwned;

#[path = "src/scene_data.rs"]
mod scene_data;

use scene_data::{Role, SceneNode};

#[derive(Reflect)]
#[allow(dead_code)]
struct AuthoredNode {
    role: Role,
    translation: [f32; 3],
    scale: [f32; 3],
    color: [f32; 3],
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=assets");
    let mut registry = TypeRegistry::default();
    registry
        .register_reflect::<AuthoredNode>()
        .insert_metadata(SceneTypeName("signal_run.node"));
    register_prefabs(&mut registry);

    let assets = Path::new("assets");
    let paths: BTreeMap<ObjectId, String> =
        ron::from_str(&fs::read_to_string(assets.join("prefabs.ron"))?)?;
    let sources: BTreeMap<_, _> = paths
        .into_iter()
        .map(|(id, path)| read_scene(&registry, &assets.join(path)).map(|scene| (id, scene)))
        .collect::<Result<_, _>>()?;
    let level_path = assets.join("signal-run.scene.ron");
    let authored = read_scene(&registry, &level_path)?;
    let resolved =
        authored.resolve_prefabs(|asset| sources.get(&ObjectId::from_u128(asset.as_u128())))?;
    let cooked = resolved.compile(|_, object, _| compile_node(&resolved, object))?;
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo provides OUT_DIR"));
    fs::write(
        output.join("signal-run.compiled.ron"),
        ron::to_string(&cooked.into_compiled())?,
    )?;
    Ok(())
}

fn read_scene<'a>(registry: &'a TypeRegistry, path: &Path) -> io::Result<Truth<'a>> {
    let read = || -> Result<_, Box<dyn Error>> {
        Ok(Truth::from_ron(registry, &fs::read_to_string(path)?)?)
    };
    read().map_err(|error| io::Error::other(format!("{}: {error}", path.display())))
}

fn property<T: DeserializeOwned + 'static>(
    object: &TruthObject,
    name: &str,
) -> io::Result<Option<T>> {
    object
        .property(name)
        .map(|value| value.read())
        .transpose()
        .map_err(io::Error::other)
}

fn compile_node(scene: &Truth<'_>, object: &TruthObject) -> io::Result<SceneNode> {
    let role: Role = property(object, "role")?.unwrap_or_default();
    let color: Option<[f32; 3]> = property(object, "color")?;
    if color.is_some_and(|color| color.iter().any(|value| !(0.0..=1.0).contains(value))) {
        return Err(io::Error::other(
            "color must contain three linear RGB values between zero and one",
        ));
    }
    let (translation, scale) = world_transform(scene, object)?;
    Ok(SceneNode {
        role,
        translation: translation.to_array(),
        scale: scale.to_array(),
        color,
    })
}

fn world_transform(scene: &Truth<'_>, object: &TruthObject) -> io::Result<(Vec3, Vec3)> {
    let mut translation = Vec3::ZERO;
    let mut scale = Vec3::ONE;
    let mut node = object;
    loop {
        let local_translation =
            Vec3::from_array(property(node, "translation")?.unwrap_or([0.0; 3]));
        let local_scale = Vec3::from_array(property(node, "scale")?.unwrap_or([1.0; 3]));
        if !local_translation.is_finite()
            || !local_scale.is_finite()
            || local_scale.min_element() <= 0.0
        {
            return Err(io::Error::other(
                "translation must be finite and scale must be finite and positive",
            ));
        }
        translation = local_translation + local_scale * translation;
        scale *= local_scale;
        let Some(parent) = node.parent() else {
            break;
        };
        node = scene
            .object(parent)
            .expect("Truth validates parent references");
    }
    if !translation.is_finite() || !scale.is_finite() || scale.min_element() <= 0.0 {
        return Err(io::Error::other(
            "composed translation or scale is out of range",
        ));
    }
    Ok((translation, scale))
}
