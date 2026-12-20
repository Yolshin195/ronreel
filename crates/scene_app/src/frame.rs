//! Кадр ролика внутри окна: окно можно растягивать, а 3D-вид и интерфейс
//! масштабируются, сохраняя пропорции видео (по бокам или сверху — чёрные
//! поля). Так окно, растянутое до размера телефона, показывает ровно то,
//! что увидит телефон. При записи окно ровно в размер кадра.

use bevy::camera::Viewport;
use bevy::prelude::*;
use bevy::window::{Monitor, PrimaryWindow, WindowResized};

use crate::scene::CameraRig;

#[derive(Resource, Clone, Copy)]
pub struct FrameAspect {
    pub width: u32,
    pub height: u32,
    /// Окно предпросмотра (не запись): подгоняем под экран при старте.
    pub preview: bool,
    /// Держать пропорции окна (в живом режиме окно свободное: рядом панель).
    pub lock: bool,
}

/// Часть окна под кадр: слева может стоять панель редактора (логические px).
#[derive(Resource, Default, Clone, Copy)]
pub struct ViewArea {
    pub left: f32,
}

/// Прямоугольник кадра с пропорциями `frame` внутри окна `window` (по центру).
pub fn fit_rect(window: UVec2, frame: UVec2) -> (UVec2, UVec2) {
    if window.x == 0 || window.y == 0 {
        return (UVec2::ZERO, UVec2::ONE);
    }
    let aspect = frame.x as f32 / frame.y as f32;
    let (w, h) = if window.x as f32 / window.y as f32 > aspect {
        ((window.y as f32 * aspect).round() as u32, window.y)
    } else {
        (window.x, (window.x as f32 / aspect).round() as u32)
    };
    let size = UVec2::new(w.max(1), h.max(1));
    ((window - size) / 2, size)
}

/// Каждый кадр: viewport камеры по пропорциям видео и масштаб интерфейса.
pub fn letterbox(
    aspect: Res<FrameAspect>,
    area: Option<Res<ViewArea>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut cameras: Query<&mut Camera, With<CameraRig>>,
    mut ui_scale: ResMut<UiScale>,
) {
    let Ok(window) = windows.single() else { return };
    let win = UVec2::new(window.physical_width(), window.physical_height());
    // Панель слева отнимает часть окна (но кадру оставляем хотя бы 64 px).
    let left = area
        .map(|a| (a.left * window.scale_factor()).round() as u32)
        .unwrap_or(0)
        .min(win.x.saturating_sub(64));
    let (mut pos, size) = fit_rect(UVec2::new(win.x - left, win.y), UVec2::new(aspect.width, aspect.height));
    pos.x += left;
    for mut cam in &mut cameras {
        let changed = cam
            .viewport
            .as_ref()
            .is_none_or(|v| v.physical_position != pos || v.physical_size != size);
        if changed {
            cam.viewport = Some(Viewport { physical_position: pos, physical_size: size, ..default() });
        }
    }
    // Интерфейс рассчитан на кадр с короткой стороной 720 логических px.
    let short = size.x.min(size.y) as f32 / window.scale_factor();
    let scale = short / 720.0;
    if (ui_scale.0 - scale).abs() > 1e-3 {
        ui_scale.0 = scale;
    }
}

/// Размер окна с пропорцией `ratio` (ширина/высота): берём сторону, которую
/// пользователь потянул сильнее, а вторую подгоняем.
pub fn lock_size(cur: Vec2, prev: Vec2, ratio: f32) -> Vec2 {
    let dw = (cur.x - prev.x).abs() / prev.x.max(1.0);
    let dh = (cur.y - prev.y).abs() / prev.y.max(1.0);
    if dw >= dh {
        Vec2::new(cur.x, (cur.x / ratio).round())
    } else {
        Vec2::new((cur.y * ratio).round(), cur.y)
    }
}

/// Окно предпросмотра меняет размер только в пропорции кадра. winit не умеет
/// закреплять пропорцию окна, поэтому после каждого изменения размера
/// подгоняем вторую сторону сами. Поля из `letterbox` остаются запасным
/// вариантом на время перетаскивания.
pub fn lock_aspect(
    aspect: Res<FrameAspect>,
    mut resized: MessageReader<WindowResized>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut last: Local<Option<Vec2>>,
) {
    let Some(ev) = resized.read().last() else { return };
    if !aspect.preview || !aspect.lock {
        return;
    }
    let Ok(mut window) = windows.single_mut() else { return };
    let cur = Vec2::new(ev.width, ev.height);
    let ratio = aspect.width as f32 / aspect.height as f32;
    let target = lock_size(cur, last.unwrap_or(cur), ratio);
    if (target - cur).abs().max_element() > 1.0 {
        window.resolution.set(target.x, target.y);
    }
    *last = Some(target);
}

/// При старте: если окно предпросмотра выше экрана, уменьшаем до 90% высоты.
pub fn fit_to_monitor(
    aspect: Res<FrameAspect>,
    monitors: Query<&Monitor>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut done: Local<bool>,
) {
    if *done || !aspect.preview {
        return;
    }
    let Some(screen_h) = monitors
        .iter()
        .map(|m| m.physical_height as f32 / m.scale_factor as f32)
        .reduce(f32::min)
    else {
        return; // мониторы ещё не известны
    };
    *done = true;
    let Ok(mut window) = windows.single_mut() else { return };
    let max_h = screen_h * 0.9;
    if window.resolution.height() > max_h {
        let k = max_h / window.resolution.height();
        let (w, h) = (window.resolution.width() * k, max_h);
        window.resolution.set(w, h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_frame_in_wide_window_is_pillarboxed() {
        let (pos, size) = fit_rect(UVec2::new(1000, 900), UVec2::new(1080, 1920));
        assert_eq!(size, UVec2::new(506, 900));
        assert_eq!(pos, UVec2::new(247, 0));
    }

    #[test]
    fn vertical_frame_in_tall_window_is_letterboxed() {
        let (pos, size) = fit_rect(UVec2::new(400, 1000), UVec2::new(1080, 1920));
        assert_eq!(size, UVec2::new(400, 711));
        assert_eq!(pos, UVec2::new(0, 144));
    }

    #[test]
    fn dragging_width_fixes_height() {
        let r = 9.0 / 16.0;
        let prev = Vec2::new(450.0, 800.0);
        assert_eq!(lock_size(Vec2::new(540.0, 805.0), prev, r), Vec2::new(540.0, 960.0));
    }

    #[test]
    fn dragging_height_fixes_width() {
        let r = 9.0 / 16.0;
        let prev = Vec2::new(450.0, 800.0);
        assert_eq!(lock_size(Vec2::new(452.0, 640.0), prev, r), Vec2::new(360.0, 640.0));
    }

    #[test]
    fn landscape_ratio() {
        let r = 16.0 / 9.0;
        let prev = Vec2::new(1280.0, 720.0);
        assert_eq!(lock_size(Vec2::new(1600.0, 730.0), prev, r), Vec2::new(1600.0, 900.0));
    }

    #[test]
    fn exact_size_fills_window() {
        let (pos, size) = fit_rect(UVec2::new(1080, 1920), UVec2::new(1080, 1920));
        assert_eq!((pos, size), (UVec2::ZERO, UVec2::new(1080, 1920)));
    }
}
