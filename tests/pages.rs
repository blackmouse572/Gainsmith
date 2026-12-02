use laravel::testing::prelude::*;

#[laravel::test]
async fn the_thread_is_the_home_page(app: Application) {
    app.get("/").await.assert_ok().assert_inertia().component("Thread");
}

#[laravel::test]
async fn every_app_shell_destination_renders_its_page(app: Application) {
    for (path, component) in [
        ("/progress", "Progress"),
        ("/context", "Context"),
        ("/activity", "Activity"),
        ("/settings", "Settings"),
    ] {
        app.get(path).await.assert_ok().assert_inertia().component(component);
    }
}

#[laravel::test]
async fn unknown_pages_are_not_found(app: Application) {
    app.get("/memory").await.assert_not_found();
}
