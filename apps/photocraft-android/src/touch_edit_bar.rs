//! The touch bar, collapsible like Drawiit's. Closed, it is one small "Touch" button in the
//! bottom-left corner. Open, it shows the edit row (Hide, Full screen, Shift, Ctrl, Alt, Undo, Redo,
//! Copy, Paste, Dup, Del) and a "Layer and font" section (New layer, Font manager, Font menu). Both
//! the bar and the panel strip on the right scroll with a finger drag, like TraceDraw's tool menu.
//! Every button runs the same command as the menus, so it shares the undo history.
//!
//! The panel strip on the right works like Drawiit's corner menu: the `»` button folds the whole strip
//! away (the `«` handle brings it back), Tools / Props / Layers / Color stay in view, and the rest
//! (Adjust, Swatch, History, Navigator, Fonts, Bar, Dock, Full) sit in a "More" group that folds too.
//! "Dock" hides or shows every editor panel at once, so the canvas gets the whole screen.
//!
//! The font manager installs .ttf / .otf / .ttc / .otc files inside the app only: drop them in
//! Download/photocraft-fonts and tap Install. They are copied into the app's own folder and loaded
//! again at every start; nothing is installed on the phone.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use craft::ui::shell::ScreenMode;
use egui::{Button, Context, ScrollArea, TextEdit, Vec2};
use photocraft_ui_egui::PhotocraftApp;
use serde_json::json;

/// The bar's state: whether it is open, the sticky modifier keys, the font search text, the panel
/// strip's on/off per panel, and whether the font manager window is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TouchModifiers {
    pub open: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub font_query: String,
    /// On or off for each entry of PANELS; empty until the strip first shows (then all on).
    pub panels: Vec<bool>,
    pub font_manager: bool,
    /// The right-hand strip folded to its `«` handle.
    pub strip_collapsed: bool,
    /// Font files already installed this run (file names), so a second tap on Install skips them.
    pub installed_files: Vec<String>,
    /// Families those files added, listed in the font manager.
    pub user_families: Vec<String>,
    /// What the last Install tap did.
    pub font_status: String,
    /// The saved fonts were loaded at start.
    pub fonts_loaded: bool,
}

const BUTTON: Vec2 = Vec2::new(64.0, 52.0); // about 48dp and up, a finger's target
const STRIP_BUTTON: Vec2 = Vec2::new(88.0, 48.0);
/// The first this many PANELS entries stay in view; the rest fold into "More".
const CORE_PANELS: usize = 4;

/// Where the app keeps installed fonts (its own folder), set once at start.
static FONT_STORE: OnceLock<PathBuf> = OnceLock::new();
/// Where the user drops font files to install them: readable with the "All files access" the log uses.
const FONT_INBOX: &str = "/storage/emulated/0/Download/photocraft-fonts";

/// Sets the app's own font folder (created if missing).
pub fn set_font_store(dir: PathBuf) {
    let _ = std::fs::create_dir_all(&dir);
    let _ = FONT_STORE.set(dir);
}

fn is_font_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc" | "otc"))
}

fn font_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file() && is_font_file(p)).collect(),
        Err(_) => Vec::new(),
    };
    files.sort();
    files
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Loads the fonts saved in the app's folder. Called once, on the first frame.
pub fn load_saved_fonts(app: &mut PhotocraftApp, ctx: &Context, mods: &mut TouchModifiers) {
    mods.fonts_loaded = true;
    let Some(store) = FONT_STORE.get() else { return };
    for path in font_files(store) {
        let name = file_name(&path);
        if mods.installed_files.contains(&name) {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let families = photocraft_ui_egui::served_fonts::install_user_font(app, ctx, bytes);
        mods.installed_files.push(name);
        for f in families {
            if !mods.user_families.contains(&f) {
                mods.user_families.push(f);
            }
        }
    }
}

/// Installs every font file in Download/photocraft-fonts that is not installed yet: registers it,
/// and copies it into the app's folder so it loads again next time.
fn install_from_inbox(app: &mut PhotocraftApp, ctx: &Context, mods: &mut TouchModifiers) {
    let _ = std::fs::create_dir_all(FONT_INBOX);
    let files = font_files(Path::new(FONT_INBOX));
    if files.is_empty() {
        mods.font_status = "No font files found. Put .ttf or .otf files in Download/photocraft-fonts, then tap Install again. (The app needs All files access.)".into();
        return;
    }
    let (mut added, mut skipped, mut failed) = (0usize, 0usize, 0usize);
    for path in files {
        let name = file_name(&path);
        if mods.installed_files.contains(&name) {
            skipped += 1;
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            failed += 1;
            continue;
        };
        let families = photocraft_ui_egui::served_fonts::install_user_font(app, ctx, bytes);
        if families.is_empty() {
            failed += 1;
            continue;
        }
        if let Some(store) = FONT_STORE.get() {
            let _ = std::fs::copy(&path, store.join(&name));
        }
        mods.installed_files.push(name);
        for f in families {
            if !mods.user_families.contains(&f) {
                mods.user_families.push(f);
            }
        }
        added += 1;
    }
    mods.font_status = format!("Installed {added}, already installed {skipped}, not a usable font {failed}.");
}

/// The panels the strip can hide or show: (button label, window command id). `window.panel.<id>`
/// with `show` true or false sets a panel.
const PANELS: &[(&str, &str)] = &[
    ("Tools", "tools"),
    ("Props", "properties"),
    ("Layers", "layers"),
    ("Color", "color"),
    ("Adjust", "adjustments"),
    ("Swatch", "swatches"),
    ("History", "history"),
    ("Navigator", "navigator"),
];

/// Draws the collapsed handle, or the open bar (and the panel strip beside it).
pub fn show(app: &mut PhotocraftApp, ctx: &Context, mods: &mut TouchModifiers) {
    if mods.font_manager {
        font_manager_window(app, ctx, mods);
    }
    panel_strip(app, ctx, mods);
    egui::Area::new(egui::Id::new("photocraft_touch_bar"))
        .anchor(egui::Align2::LEFT_BOTTOM, Vec2::new(12.0, -12.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            if !mods.open {
                if ui.add(Button::new("Touch").min_size(BUTTON)).clicked() {
                    mods.open = true;
                }
                return;
            }
            // Scrolls with a finger drag on touch screens, so every button can be reached.
            ScrollArea::both().max_height(340.0).show(ui, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.add(Button::new("Hide").min_size(BUTTON)).clicked() {
                            mods.open = false;
                        }
                        let full = app.ui.view.screen_mode != ScreenMode::Standard;
                        let label = if full { "Exit full" } else { "Full screen" };
                        if ui.add(Button::new(label).min_size(BUTTON)).clicked() {
                            app.ui.view.screen_mode = if full { ScreenMode::Standard } else { ScreenMode::FullScreen };
                        }
                        ui.toggle_value(&mut mods.shift, "Shift");
                        ui.toggle_value(&mut mods.ctrl, "Ctrl");
                        ui.toggle_value(&mut mods.alt, "Alt");
                    });
                    ui.horizontal(|ui| {
                        if ui.add(Button::new("Undo").min_size(BUTTON)).clicked() {
                            run(app, "edit.undo");
                        }
                        if ui.add(Button::new("Redo").min_size(BUTTON)).clicked() {
                            run(app, "edit.redo");
                        }
                        if ui.add(Button::new("Copy").min_size(BUTTON)).clicked() {
                            run(app, "edit.copy");
                        }
                        if ui.add(Button::new("Paste").min_size(BUTTON)).clicked() {
                            run(app, "edit.paste");
                        }
                        if ui.add(Button::new("Dup").min_size(BUTTON)).clicked() {
                            run(app, "edit.copy");
                            run(app, "edit.paste");
                        }
                        if ui.add(Button::new("Del").min_size(BUTTON)).clicked() {
                            run(app, "edit.clear");
                        }
                    });
                    let _ = egui::CollapsingHeader::new("Layer and font")
                        .default_open(false)
                        .show(ui, |ui| {
                            if ui.add(Button::new("New layer").min_size(BUTTON)).clicked() {
                                run(app, "layer.new.layer");
                            }
                            if ui.add(Button::new("Font manager").min_size(BUTTON)).clicked() {
                                mods.font_manager = !mods.font_manager;
                            }
                            font_menu(app, ui, mods);
                        });
                });
            });
        });
}

/// A vertical strip on the right edge, like Drawiit's corner menu. `»` folds it to a `«` handle.
/// Core panels stay in view; the rest sit in a "More" group that folds too. A selected panel
/// button means the panel is shown. Scrolls with a finger drag.
fn panel_strip(app: &mut PhotocraftApp, ctx: &Context, mods: &mut TouchModifiers) {
    if mods.panels.len() != PANELS.len() {
        mods.panels = vec![true; PANELS.len()];
    }
    egui::Area::new(egui::Id::new("photocraft_panel_strip"))
        .anchor(egui::Align2::RIGHT_CENTER, Vec2::new(-12.0, 0.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.vertical(|ui| {
                        let handle = if mods.strip_collapsed { "\u{ab}" } else { "\u{bb}" };
                        if ui.add(Button::new(handle).min_size(STRIP_BUTTON)).clicked() {
                            mods.strip_collapsed = !mods.strip_collapsed;
                        }
                        if mods.strip_collapsed {
                            return;
                        }
                        for i in 0..CORE_PANELS {
                            panel_button(app, ui, mods, i);
                        }
                        let _ = egui::CollapsingHeader::new("More").default_open(false).show(ui, |ui| {
                            for i in CORE_PANELS..PANELS.len() {
                                panel_button(app, ui, mods, i);
                            }
                            if ui.add(Button::new("Fonts").selected(mods.font_manager).min_size(STRIP_BUTTON)).clicked() {
                                mods.font_manager = !mods.font_manager;
                            }
                            if ui.add(Button::new("Bar").selected(mods.open).min_size(STRIP_BUTTON)).clicked() {
                                mods.open = !mods.open;
                            }
                            // Hides or shows every panel at once.
                            let docks_on = mods.panels.iter().any(|p| *p);
                            if ui.add(Button::new("Dock").selected(docks_on).min_size(STRIP_BUTTON)).clicked() {
                                let show = !docks_on;
                                for (i, (_, id)) in PANELS.iter().enumerate() {
                                    mods.panels[i] = show;
                                    let _ = app.run(&format!("window.panel.{id}"), json!({"show": show}));
                                }
                            }
                            let full = app.ui.view.screen_mode != ScreenMode::Standard;
                            if ui.add(Button::new("Full").selected(full).min_size(STRIP_BUTTON)).clicked() {
                                app.ui.view.screen_mode = if full { ScreenMode::Standard } else { ScreenMode::FullScreen };
                            }
                        });
                    });
                });
            });
        });
}

fn panel_button(app: &mut PhotocraftApp, ui: &mut egui::Ui, mods: &mut TouchModifiers, i: usize) {
    let (label, id) = PANELS[i];
    let on = mods.panels[i];
    if ui.add(Button::new(label).selected(on).min_size(STRIP_BUTTON)).clicked() {
        mods.panels[i] = !on;
        let _ = app.run(&format!("window.panel.{id}"), json!({"show": !on}));
    }
}

/// The font manager: installs font files inside the app, lists the editor's font families with a
/// search box. Tapping a family makes it the type tool's font.
fn font_manager_window(app: &mut PhotocraftApp, ctx: &Context, mods: &mut TouchModifiers) {
    let mut open = true;
    egui::Window::new("Font manager")
        .open(&mut open)
        .default_width(300.0)
        .show(ctx, |ui| {
            if ui.add(Button::new("Install fonts").min_size(Vec2::new(160.0, 48.0))).clicked() {
                install_from_inbox(app, ctx, mods);
            }
            ui.label("Put .ttf / .otf files in Download/photocraft-fonts, then tap Install. They stay inside this app only.");
            if !mods.font_status.is_empty() {
                ui.label(mods.font_status.clone());
            }
            if !mods.user_families.is_empty() {
                let _ = egui::CollapsingHeader::new(format!("Installed in app ({})", mods.user_families.len()))
                    .default_open(false)
                    .show(ui, |ui| {
                        for name in mods.user_families.clone() {
                            if ui.selectable_label(app.ui.tool_options.type_font == name, name.as_str()).clicked() {
                                app.ui.tool_options.type_font = name;
                            }
                        }
                    });
            }
            ui.separator();
            let current = app.ui.tool_options.type_font.clone();
            ui.label(format!("Current font: {current}"));
            ui.add(
                TextEdit::singleline(&mut mods.font_query)
                    .hint_text("Search fonts")
                    .desired_width(f32::INFINITY),
            );
            let query = mods.font_query.trim().to_lowercase();
            let names = photocraft_ui_egui::font_family_names();
            let matches: Vec<String> = names
                .into_iter()
                .filter(|n| query.is_empty() || n.to_lowercase().contains(&query))
                .collect();
            ui.label(format!("{} fonts", matches.len()));
            ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                for name in &matches {
                    if ui.selectable_label(*name == current, name.as_str()).clicked() {
                        app.ui.tool_options.type_font = name.clone();
                    }
                }
            });
        });
    if !open {
        mods.font_manager = false;
    }
}

/// A menu with a search box on top: type part of a font name and the list narrows to the matches.
fn font_menu(app: &mut PhotocraftApp, ui: &mut egui::Ui, mods: &mut TouchModifiers) {
    let current = app.ui.tool_options.type_font.clone();
    ui.menu_button(format!("Font: {current}"), |ui| {
        ui.set_min_width(240.0);
        ui.add(
            TextEdit::singleline(&mut mods.font_query)
                .hint_text("Search fonts")
                .desired_width(f32::INFINITY),
        );
        let query = mods.font_query.trim().to_lowercase();
        ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for name in photocraft_ui_egui::font_family_names() {
                if !query.is_empty() && !name.to_lowercase().contains(&query) {
                    continue;
                }
                if ui.selectable_label(name == current, &name).clicked() {
                    app.ui.tool_options.type_font = name;
                    mods.font_query.clear();
                    ui.close();
                }
            }
        });
    });
}

fn run(app: &mut PhotocraftApp, id: &str) {
    // Errors (for example Undo with nothing to undo) are shown by the editor, not here.
    let _ = app.run(id, json!({}));
}
