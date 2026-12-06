//! Photos the Member sends in the Thread: plates and PT sheets. They live on the private default disk under the
//! Member's own folder and are only served through a handler that checks who is asking.

use std::io::Cursor;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use laravel::http::UploadedFile;
use laravel::storage;

use crate::ai::Image;
use crate::models::Message;

/// The largest photo the Thread takes, in kilobytes. Phones send 2–5 MB; the composer shrinks most before upload.
pub const LARGEST_KB: u64 = 10_240;

fn folder_of(member_id: i64) -> String {
    format!("photos/{member_id}")
}

/// Saves an uploaded photo under the Member's folder and returns its path.
pub async fn store(member_id: i64, file: &UploadedFile) -> laravel::Result<String> {
    file.store(folder_of(member_id)).await
}

/// Jev only reads JPEG and PNG photos between 256 and 1,568 px a side and at least 78,400 px in all, and it does not
/// turn a phone photo the way its EXIF says. The main models read photos of that size well too.
const LONGEST_SIDE: u32 = 1568;
const SHORTEST_SIDE: u32 = 256;
const FEWEST_PIXELS: f64 = 78_400.0;

/// Reads a stored photo for the models, upright and at a size every provider takes. The stored original is kept as
/// it is; a photo that can't be decoded goes as it was sent.
pub async fn image(path: &str) -> laravel::Result<Image> {
    let bytes = storage::get_with_limit(path, LARGEST_KB * 1024).await?;
    let fallback = media_type(path);
    let (bytes, media_type) = tokio::task::spawn_blocking(move || match fit(&bytes) {
        Some(fitted) => (fitted, "image/jpeg"),
        None => (bytes.to_vec(), fallback),
    })
    .await
    .map_err(laravel::Error::from)?;

    Ok(Image {
        media_type: media_type.into(),
        base64: STANDARD.encode(bytes),
    })
}

/// Turns the photo upright and scales it into the size providers take, as a JPEG. `None` when it can't be decoded or
/// is already a JPEG of the right size and way up.
fn fit(bytes: &[u8]) -> Option<Vec<u8>> {
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let format = reader.format();
    let mut decoder = reader.into_decoder().ok()?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut photo = DynamicImage::from_decoder(decoder).ok()?;
    photo.apply_orientation(orientation);

    let (width, height) = fitted_size(photo.width(), photo.height());
    let resized = (width, height) != (photo.width(), photo.height());
    if !resized && orientation == Orientation::NoTransforms && format == Some(ImageFormat::Jpeg) {
        return None;
    }
    if resized {
        photo = photo.resize_exact(width, height, FilterType::Lanczos3);
    }

    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 85)
        .encode_image(&photo.to_rgb8())
        .ok()?;

    Some(jpeg)
}

/// The size a photo of `width` × `height` is sent at: shrunk to fit the longest side, or grown to the smallest size
/// providers read, keeping its shape.
pub fn fitted_size(width: u32, height: u32) -> (u32, u32) {
    let (w, h) = (f64::from(width.max(1)), f64::from(height.max(1)));
    let most = f64::from(LONGEST_SIDE) / w.max(h);
    let least = (f64::from(SHORTEST_SIDE) / w.min(h)).max((FEWEST_PIXELS / (w * h)).sqrt());
    let scale = least.max(1.0).min(most);
    if scale == 1.0 {
        return (width, height);
    }

    let side = |length: f64| {
        let scaled = length * scale;
        let scaled = if scale > 1.0 { scaled.ceil() } else { scaled.round() };
        (scaled as u32).clamp(1, LONGEST_SIDE)
    };

    (side(w), side(h))
}

/// Deletes a photo and clears it from the message that carried it, so nothing points at a missing file.
pub async fn forget(member_id: i64, path: &str) -> laravel::Result<()> {
    Message::query()
        .filter(Message::user_id.eq(member_id))
        .filter(Message::photo_path.eq(path))
        .update()
        .photo_path(None::<String>)
        .await?;

    storage::delete(path).await
}

/// Deletes every photo the Member sent, for account deletion.
pub async fn forget_all(member_id: i64) -> laravel::Result<()> {
    storage::delete_directory(&folder_of(member_id)).await
}

fn media_type(path: &str) -> &'static str {
    match path.rsplit('.').next().map(str::to_ascii_lowercase).as_deref() {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "image/jpeg",
    }
}
