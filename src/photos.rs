//! Photos the Member sends in the Thread: plates and PT sheets. They live on the private default disk under the
//! Member's own folder and are only served through a handler that checks who is asking.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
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

/// Reads a stored photo for the main model.
pub async fn image(path: &str) -> laravel::Result<Image> {
    let bytes = storage::get_with_limit(path, LARGEST_KB * 1024).await?;

    Ok(Image {
        media_type: media_type(path).into(),
        base64: STANDARD.encode(bytes),
    })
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
