use laravel::broadcast::Channels;
use laravel::prelude::*;

use crate::models::User;

pub fn routes(channel: &mut Channels) {
    channel.private("members.{member}", member);
}

/// Only the Member hears their own Thread.
async fn member(Params(member): Params<i64>, user: Authenticated<User>) -> bool {
    member == user.id
}
