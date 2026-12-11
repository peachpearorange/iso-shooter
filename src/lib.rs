mod app;
mod camera;
mod controls;
mod game;
mod station_gen;
mod hud;
mod level;
mod mesh;
mod models;
mod palette;
mod props;
mod render;
mod tuning;

pub use app::run;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::activity::WindowManagerFlags;
    use winit::platform::android::EventLoopBuilderExtAndroid;
    android.set_window_flags(WindowManagerFlags::FULLSCREEN, WindowManagerFlags::empty());
    let event_loop = winit::event_loop::EventLoop::builder().with_android_app(android).build().expect("event loop");
    run(event_loop);
}
