pub mod undo;

use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};

pub async fn index() -> Page {
    head::merge(Head::new().title("Activity"));

    inertia::render("Activity", props! {})
}
