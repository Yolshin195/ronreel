//! Кодирование кадров в GIF (общая палитра + прозрачные неизменившиеся пиксели).

use image::RgbaImage;

/// Кодирует кадры в зацикленный GIF. Возвращает число кадров.
///
/// Одна общая палитра на весь ролик (255 цветов), а пиксели, не
/// изменившиеся с прошлого кадра, пишутся прозрачными — так файл
/// получается в разы меньше, чем при палитре на каждый кадр.
pub fn write_gif(
    path: &std::path::Path,
    fps: u32,
    frames: impl IntoIterator<Item = RgbaImage>,
) -> Result<usize, String> {
    let frames: Vec<RgbaImage> = frames.into_iter().collect();
    let Some(first) = frames.first() else { return Err("нет кадров".into()) };
    let (w, h) = first.dimensions();
    if frames.iter().any(|f| f.dimensions() != (w, h)) {
        return Err("кадры разного размера".into());
    }
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }

    // Палитра по выборке кадров.
    let step = (frames.len() / 12).max(1);
    let mut sample = Vec::new();
    for f in frames.iter().step_by(step) {
        sample.extend_from_slice(f.as_raw());
    }
    let nq = color_quant::NeuQuant::new(10, 255, &sample);
    let mut palette = nq.color_map_rgb();
    palette.extend_from_slice(&[0, 0, 0]); // индекс 255 — прозрачный
    const TRANSPARENT: u8 = 255;

    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = gif::Encoder::new(std::io::BufWriter::new(file), w as u16, h as u16, &palette)
        .map_err(|e| e.to_string())?;
    enc.set_repeat(gif::Repeat::Infinite).map_err(|e| e.to_string())?;
    // Задержка в сотых долях секунды. При 15 fps это 6.67, поэтому
    // чередуем 7 и 6 так, чтобы общая длина ролика не плыла.
    let at = |i: usize| (i as f32 * 100.0 / fps as f32).round() as u16;

    // Пиксель не перерисовываем, если то, что уже видно на экране, отличается
    // от настоящего цвета не больше чем на NEAR по каждому каналу. Ошибка не
    // копится (сравниваем с настоящим кадром), статичные места не «кипят»,
    // а файл заметно меньше.
    const NEAR: i32 = 14;
    let close = |idx: u8, px: &[u8; 4]| {
        let i = idx as usize * 3;
        (0..3).all(|k| (palette[i + k] as i32 - px[k] as i32).abs() <= NEAR)
    };
    // То, что сейчас видно на экране после всех кадров.
    let mut shown: Option<Vec<u8>> = None;
    for (i, img) in frames.iter().enumerate() {
        let delay = at(i + 1) - at(i);
        let indices: Vec<u8> = img.pixels().map(|p| nq.index_of(&p.0) as u8).collect();
        let buffer: Vec<u8> = match &mut shown {
            Some(shown) => indices
                .iter()
                .zip(img.pixels())
                .zip(shown.iter_mut())
                .map(|((&now, px), was)| {
                    if now == *was || close(*was, &px.0) {
                        TRANSPARENT
                    } else {
                        *was = now;
                        now
                    }
                })
                .collect(),
            None => {
                shown = Some(indices.clone());
                indices
            }
        };
        let mut frame = gif::Frame::from_indexed_pixels(w as u16, h as u16, buffer, Some(TRANSPARENT));
        frame.delay = delay;
        frame.dispose = gif::DisposalMethod::Keep;
        enc.write_frame(&frame).map_err(|e| e.to_string())?;
    }
    Ok(frames.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_looping_gif() {
        let path = std::env::temp_dir().join(format!("scene_app_gif_test_{}.gif", std::process::id()));
        let frames = (0..3).map(|i| RgbaImage::from_pixel(8, 8, image::Rgba([i * 80, 0, 0, 255])));
        assert_eq!(write_gif(&path, 10, frames).unwrap(), 3);
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"GIF89a"));
        assert!(bytes.windows(11).any(|w| w == b"NETSCAPE2.0")); // зацикливание
        std::fs::remove_file(&path).ok();
    }
}
