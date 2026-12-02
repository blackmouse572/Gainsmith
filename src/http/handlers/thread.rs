use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};

use crate::http::handlers::context::Context;
use crate::models::User;

#[laravel::auth::page(home)]
pub async fn show(member: Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Thread"));

    Ok(inertia::render(
        "Thread",
        props! { context => Context::of(member.id).await? },
    ))
}
