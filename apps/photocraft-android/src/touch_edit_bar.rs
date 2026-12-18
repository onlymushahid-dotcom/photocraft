//! The touch bar, collapsible like Drawiit's. Closed, it is one small "Touch" button in the
//! bottom-left corner. Open, it shows the edit row (Hide, Full screen, Shift, Ctrl, Alt, Undo, Redo,
//! Copy, Paste, Dup, Del) and a "Layer and font" section (New layer, Font manager, Font menu). Both
//! the bar and the panel strip on the right scroll with a finger drag, like TraceDraw's tool menu.
//! Every button runs the same command as the menus, so it shares the undo history.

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
}

const BUTTON: Vec2 = Vec2::new(64.0, 52.0); // about 48dp and up, a finger's target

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
    if mods.open {
        panel_strip(app, ctx, mods);
    }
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

/// A vertical strip on the right edge: one button per panel. Selected means shown. Scrolls with a
/// finger drag. Drawn only while the touch bar is open.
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
                        for (i, (label, id)) in PANELS.iter().enumerate() {
                            let on = mods.panels[i];
                            let button = Button::new(*label).selected(on).min_size(Vec2::new(88.0, 48.0));
                            if ui.add(button).clicked() {
                                mods.panels[i] = !on;
                                let _ = app.run(&format!("window.panel.{id}"), json!({"show": !on}));
                            }
                        }
                    });
                });
            });
        });
}

/// The font manager (first version): the editor's font families, with a search box. Tapping a family
/// makes it the type tool's font.
fn font_manager_window(app: &mut PhotocraftApp, ctx: &Context, mods: &mut TouchModifiers) {
    let mut open = true;
    egui::Window::new("Font manager")
        .open(&mut open)
        .default_width(300.0)
        .show(ctx, |ui| {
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
