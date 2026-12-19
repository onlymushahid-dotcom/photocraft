//! Photocraft on Android: the Photocraft editor in a native window.
//!
//! Same startup as the desktop app (`apps/photocraft/src/main.rs`): the context is set up with
//! `PhotocraftApp::setup_context` (fonts, the craft shell, image loaders, the theme), then the app is
//! built on it with `with_context`. Photocraft's own `eframe::App` runs the frames; this shell only
//! adds the touch-twin filter the browser shell uses, and the crash and heartbeat log of the Drawiit app.
//!
//! Only compiled for `target_os = "android"`.

#![cfg(target_os = "android")]

use std::sync::atomic::{AtomicUsize, Ordering};
mod picker;

use std::sync::Mutex;

mod touch_edit_bar;

use egui::Context;
use photocraft_engine::Session;
use photocraft_ui_egui::{PhotocraftApp, Services};

/// Where the app writes its log, readable from Termux: `cat /sdcard/Download/photocraft-crash.txt`.
/// The file needs the "All files access" permission, granted once in Settings.
const LOG_PATH: &str = "/storage/emulated/0/Download/photocraft-crash.txt";

static FRAMES: AtomicUsize = AtomicUsize::new(0);
static STAGE: Mutex<&'static str> = Mutex::new("start");
static INPUT_LOGGED: AtomicUsize = AtomicUsize::new(0);

fn log_append(text: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(LOG_PATH) {
        let _ = f.write_all(text.as_bytes());
    }
}

fn set_stage(stage: &'static str) {
    if let Ok(mut s) = STAGE.lock() {
        *s = stage;
    }
}

fn log_input(raw: &egui::RawInput) {
    for ev in &raw.events {
        let interesting = matches!(
            ev,
            egui::Event::PointerButton { .. }
                | egui::Event::PointerMoved(_)
                | egui::Event::Touch { .. }
                | egui::Event::Key { .. }
                | egui::Event::MouseWheel { .. }
        );
        if interesting && INPUT_LOGGED.fetch_add(1, Ordering::Relaxed) < 300 {
            log_append(&format!("INPUT {ev:?}\n"));
        }
    }
}

fn start_heartbeat() {
    std::thread::spawn(|| {
        let start = std::time::Instant::now();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let stage = STAGE.lock().map(|s| *s).unwrap_or("?");
            let frames = FRAMES.load(Ordering::Relaxed);
            log_append(&format!("BEAT t={}s frames={} stage={}\n", start.elapsed().as_secs(), frames, stage));
        }
    });
}

fn install_panic_log() {
    std::panic::set_hook(Box::new(|info| {
        let bt = std::backtrace::Backtrace::force_capture();
        let _ = std::fs::write(LOG_PATH, format!("PANIC: {info}\n\nBACKTRACE:\n{bt}\n"));
    }));
}

/// Photocraft's own app, with the touch-twin filter the browser shell puts in front of it.
struct AndroidShell {
    app: Box<PhotocraftApp>,
    mods: touch_edit_bar::TouchModifiers,
    file_panels: craft::dialogs::service::FilePanels,
    picker: picker::Picker,
}

impl eframe::App for AndroidShell {
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        set_stage("input");
        log_input(raw);
        // A tap reaches eframe as pointer and touch events: keep one press per tap (as the browser shell does).
        photocraft_ui_egui::touch_twins::drop_twins(ctx, raw);
        eframe::App::raw_input_hook(&mut *self.app, ctx, raw);
    }

    fn logic(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        FRAMES.fetch_add(1, Ordering::Relaxed);
        set_stage("logic");
        eframe::App::logic(&mut *self.app, ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        set_stage("ui");
        eframe::App::ui(&mut *self.app, ui, frame);
        craft::ui::shell::WindowDialogs::of(ui.ctx(), &craft::ui::runtime::env::WindowKey::main())
            .with(|dialogs| self.file_panels.pump_with(dialogs, Some(&*frame)));
        self.picker.show(ui.ctx());
        touch_edit_bar::show(&mut self.app, ui.ctx(), &mut self.mods);
        set_stage("ui done");
    }

    fn on_exit(&mut self) {
        eframe::App::on_exit(&mut *self.app);
    }
}

/// The phone layout: the editor starts in full screen. Set false to return to the desktop layout.
const PHONE_LAYOUT: bool = true;

#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("photocraft"),
    );
    log::info!("Photocraft starting");
    // Scratch files go to the app's own folder: /data/local/tmp is not writable on Android.
    if let Some(dir) = app.internal_data_path() {
        let tmp = dir.join("tmp");
        let _ = std::fs::create_dir_all(&tmp);
        // SAFETY: set before any other thread starts and before the editor reads the environment.
        unsafe { std::env::set_var("TMPDIR", &tmp) };
    }
    install_panic_log();
    start_heartbeat();
    log_append("Photocraft started. If you see this but no PANIC below, the app was closed by Android.\n");

    let options = eframe::NativeOptions {
        android_app: Some(app),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    let result = eframe::run_native(
        "Photocraft",
        options,
        Box::new(|cc| {
            let ctx = cc.egui_ctx.clone();
            // The desktop's startup without a window: fonts, the craft shell, image loaders and the theme.
            PhotocraftApp::setup_context(&ctx, Default::default());
            // The file dialogs: the editor asks for Open, Save and Export through this service; the in-app
            // picker answers them, and the shell pumps the dialogs each frame (see `ui`).
            let wake_ctx = ctx.clone();
            let (files, file_panels) = craft::dialogs::service::FileService::new(
                craft::dialogs::Wake::new(move || wake_ctx.request_repaint()),
            );
            let mut editor = PhotocraftApp::with_context(
                ctx,
                Session::new(),
                Services { files: Some(std::sync::Arc::new(files)), ..Default::default() },
            );
            // Phone layout: start in full screen, so the canvas fills the phone. The touch bar's Full screen
            // button brings the chrome back. Set PHONE_LAYOUT to false to return to the desktop layout.
            if PHONE_LAYOUT {
                editor.ui.view.screen_mode = craft::ui::shell::ScreenMode::FullScreen;
            }
            Ok(Box::new(AndroidShell { app: editor, mods: Default::default(), file_panels, picker: Default::default() }))
        }),
    );

    if let Err(e) = result {
        log::error!("Photocraft could not open its window: {e}");
    }
}
