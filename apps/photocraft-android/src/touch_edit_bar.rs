//! The floating touch bar: Shift, Ctrl and Alt keys, New layer and Font, then Undo, Redo, Copy,
//! Paste, Dup and Del. Each button runs the same command as the menus, so it shares the undo
//! history. Dup is a copy followed by a paste. Del is the Clear command (`edit.clear`).

use egui::{Button, Context, ScrollArea, TextEdit, Vec2};
use photocraft_ui_egui::PhotocraftApp;
use serde_json::json;

/// The sticky modifier keys, and the text typed into the font search.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TouchModifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub font_query: String,
}

/// Draws the bar in the bottom-left corner over the canvas.
pub fn show(app: &mut PhotocraftApp, ctx: &Context, mods: &mut TouchModifiers) {
    egui::Area::new(egui::Id::new("photocraft_touch_bar"))
        .anchor(egui::Align2::LEFT_BOTTOM, Vec2::new(12.0, -12.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let size = Vec2::new(64.0, 40.0);
                ui.horizontal(|ui| {
                    ui.toggle_value(&mut mods.shift, "Shift");
                    ui.toggle_value(&mut mods.ctrl, "Ctrl");
                    ui.toggle_value(&mut mods.alt, "Alt");
                    if ui.add(Button::new("Del").min_size(size)).clicked() {
                        run(app, "edit.clear");
                    }
                });
                ui.horizontal(|ui| {
                    if ui.add(Button::new("New layer").min_size(size)).clicked() {
                        run(app, "layer.new.layer");
                    }
                    font_menu(app, ui, mods);
                });
                ui.horizontal(|ui| {
                    if ui.add(Button::new("Undo").min_size(size)).clicked() {
                        run(app, "edit.undo");
                    }
                    if ui.add(Button::new("Redo").min_size(size)).clicked() {
                        run(app, "edit.redo");
                    }
                    if ui.add(Button::new("Copy").min_size(size)).clicked() {
                        run(app, "edit.copy");
                    }
                    if ui.add(Button::new("Paste").min_size(size)).clicked() {
                        run(app, "edit.paste");
                    }
                    if ui.add(Button::new("Dup").min_size(size)).clicked() {
                        run(app, "edit.copy");
                        run(app, "edit.paste");
                    }
                });
            });
        });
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
