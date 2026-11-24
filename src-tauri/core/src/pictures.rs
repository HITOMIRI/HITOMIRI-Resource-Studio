use crate::{
    Result,
    project::{Picture, asset_path},
};
use image::{DynamicImage, ImageReader, Limits, imageops::FilterType};
use std::{fs, io::Cursor, path::Path};

pub const PORTRAITS: [(&str, (u32, u32)); 3] =
    [("sm", (128, 128)), ("md", (420, 295)), ("lg", (1024, 1300))];
pub const NAMEPLATE: (u32, u32) = (576, 228);
pub const VOICE_COVER: (u32, u32) = (370, 254);

pub fn decode(data: &[u8]) -> Result<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(data)).with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    reader.limits(limits);
    Ok(reader.decode()?)
}

pub fn render(root: &Path, edit: &Picture, size: (u32, u32)) -> Result<Vec<u8>> {
    if !(1.0..=5.0).contains(&edit.zoom)
        || !(-1.0..=1.0).contains(&edit.x)
        || !(-1.0..=1.0).contains(&edit.y)
    {
        return Err("裁切参数超出范围".into());
    }
    let raw = fs::read(asset_path(root, &edit.asset)?)?;
    let source = decode(&raw)?;
    let mut result = Cursor::new(Vec::new());
    if edit.original_size {
        if raw.starts_with(b"\x89PNG\r\n\x1a\n") && source.color() == image::ColorType::Rgba8 {
            return Ok(raw);
        }
        source
            .into_rgba8()
            .write_to(&mut result, image::ImageFormat::Png)?;
    } else {
        let (width, height) = (source.width() as f64, source.height() as f64);
        let ratio = size.0 as f64 / size.1 as f64;
        let width_crop = ((width.min(height * ratio) / edit.zoom).round() as u32).max(1);
        let height_crop = ((height.min(width / ratio) / edit.zoom).round() as u32).max(1);
        let left = ((width - width_crop as f64) * (edit.x + 1.0) / 2.0).round() as u32;
        let top = ((height - height_crop as f64) * (edit.y + 1.0) / 2.0).round() as u32;
        source
            .crop_imm(left, top, width_crop, height_crop)
            .resize_exact(size.0, size.1, FilterType::Lanczos3)
            .into_rgba8()
            .write_to(&mut result, image::ImageFormat::Png)?;
    }
    Ok(result.into_inner())
}
