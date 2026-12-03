use laravel::auth::Authenticated;
use laravel::storage::{self, FileResponse};

use crate::models::{Message, User};

/// The photo a Member sent, only to that Member. Photos are private and never served from a public path.
pub async fn show(member: Authenticated<User>, message: Message) -> laravel::Result<FileResponse> {
    match &message.photo_path {
        Some(path) if message.user_id == member.id => storage::response(path),
        _ => Err(laravel::abort(404)),
    }
}
