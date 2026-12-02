use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};

pub async fn show() -> Page {
    head::merge(Head::new().title("Settings"));

    inertia::render("Settings", props! {})
}
