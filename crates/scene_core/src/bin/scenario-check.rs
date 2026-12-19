//! Проверка сценария без окна: парсит RON, валидирует и печатает timeline.
//! `cargo run -p scene_core --bin scenario-check -- assets/scenarios/first.ron`

use scene_core::{set, Scenario, SceneDef, Timeline};
use std::path::Path;

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "assets/scenarios/first.ron".into());
    let scenario = match Scenario::load(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("ошибка: {e}");
            std::process::exit(1);
        }
    };
    let mut errors: Vec<String> = scenario.validate().iter().map(|e| e.to_string()).collect();
    // assets/scenarios/x.ron -> assets/
    let assets = Path::new(&path).parent().and_then(Path::parent).unwrap_or(Path::new("assets"));
    match SceneDef::load(set::scene_path(assets, &scenario.scene)) {
        Ok(scene) => {
            errors.extend(scene.validate());
            errors.extend(scenario.validate_with_scene(&scene).iter().map(|e| e.message.clone()));
            let missing = scene.missing_models(assets);
            println!(
                "сцена «{}»: {} объектов, актёры: {}",
                scene.name,
                scene.objects.len(),
                scene.actors.keys().cloned().collect::<Vec<_>>().join(", ")
            );
            if !missing.is_empty() {
                println!("нет моделей (будут заглушки): {}", missing.join(", "));
            }
        }
        Err(e) => errors.push(e),
    }
    let (w, h) = scenario.format.resolution();
    println!(
        "«{}»: {:?} {w}x{h}, {} шагов, длина {:.1} с",
        scenario.title,
        scenario.format,
        scenario.steps.len(),
        scenario.length()
    );
    for step in Timeline::new(&scenario).steps() {
        let d = step.action.duration();
        let kind = if d > 0.0 { format!("{d:.1} с") } else { "мгновенно".into() };
        println!("{:>6.2}  {:<8} {:<16} {kind}", step.at, step.actor, step.action.name());
    }
    if !errors.is_empty() {
        for e in &errors {
            eprintln!("ошибка: {e}");
        }
        std::process::exit(2);
    }
}
