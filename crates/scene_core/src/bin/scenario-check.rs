//! Проверка без окна: сценарий (assets/scenarios/*.ron) или сцена
//! (assets/scenes/*.ron). Печатает ошибки, timeline и недостающие модели.
//!
//! `cargo run -p scene_core --bin scenario-check -- assets/scenarios/camper_workday.ron`
//! `cargo run -p scene_core --bin scenario-check -- assets/scenes/office.ron`
//! Код выхода: 0 — всё хорошо, 1 — файл не читается, 2 — ошибки проверки.

use scene_core::{set, Scenario, SceneDef, Timeline};
use std::path::Path;

fn fail(msg: &str) -> ! {
    eprintln!("ошибка: {msg}");
    std::process::exit(1);
}

/// Печатает сцену и возвращает её ошибки.
fn check_scene(scene: &SceneDef, assets: &Path) -> Vec<String> {
    println!(
        "сцена «{}»: {} объектов, {} источников света, актёры: {}",
        scene.name,
        scene.objects.len(),
        scene.lights.len(),
        scene.actors.keys().cloned().collect::<Vec<_>>().join(", ")
    );
    let missing = scene.missing_models(assets);
    if !missing.is_empty() {
        println!("нет моделей в assets/models (будут заглушки): {}", missing.join(", "));
    }
    scene.validate()
}

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "assets/scenarios/camper_workday.ron".into());
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| fail(&format!("{path}: {e}")));
    // assets/<scenarios|scenes>/x.ron -> assets/
    let assets = Path::new(&path).parent().and_then(Path::parent).unwrap_or(Path::new("assets"));

    let errors = if text.contains("SceneDef(") {
        let scene = SceneDef::from_ron(&text).unwrap_or_else(|e| fail(&format!("{path}: {e}")));
        check_scene(&scene, assets)
    } else {
        let mut scenario = Scenario::from_ron(&text).unwrap_or_else(|e| fail(&format!("{path}: {e}")));
        // WalkTo, Sit, LookAt — в пути и посадки, как в движке.
        if !scenario.in_valley()
            && let Ok(scene) = SceneDef::load(set::scene_path(assets, &scenario.scene))
        {
            match scene_core::director::Director::expand(&scenario, &scene) {
                Ok(s) => scenario = s,
                Err(e) => fail(&e),
            }
        }
        let mut errors: Vec<String> = scenario.validate().iter().map(|e| e.to_string()).collect();
        let (w, h) = scenario.format.resolution();
        println!(
            "«{}»: {:?} {w}x{h}, {} шагов, длина {:.1} с, обложка на {:.1} с{}",
            scenario.title,
            scenario.format,
            scenario.steps.len(),
            scenario.length(),
            scenario.cover_time(),
            scenario.cover_title().map(|t| format!(" «{t}»")).unwrap_or_default()
        );
        match SceneDef::load(set::scene_path(assets, &scenario.scene)) {
            Ok(scene) => {
                errors.extend(check_scene(&scene, assets));
                errors.extend(scenario.validate_with_scene(&scene).iter().map(|e| e.message.clone()));
            }
            Err(e) => errors.push(e),
        }
        for step in Timeline::new(&scenario).steps() {
            let d = step.action.duration();
            let kind = if d > 0.0 { format!("{d:.1} с") } else { "мгновенно".into() };
            println!("{:>6.2}  {:<8} {:<16} {kind}", step.at, step.actor, step.action.name());
        }
        errors
    };
    if errors.is_empty() {
        println!("ok");
    } else {
        for e in &errors {
            eprintln!("ошибка: {e}");
        }
        std::process::exit(2);
    }
}
