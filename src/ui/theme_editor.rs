use std::fs;

use eframe::egui::{
    self, Align, Color32, Frame, Label, Layout, Margin, Modal, Response, RichText, Sense, Stroke,
    StrokeKind, TextEdit, Ui,
};

use crate::settings::ThemeChoice;
use crate::ui::settings::{
    action_button, body_font, card, divider, field_label, helper_text, mix, pill, small_font,
    title_font,
};
use crate::ui::theme::{self, ThemeBase, ThemeColors};
use crate::ui::{UiEvent, UiState, View};

pub struct ThemeEditorState {
    pub original_file: Option<String>,
    pub name: String,
    pub base: ThemeBase,
    pub colors: ThemeColors,
    pub error: Option<String>,
}

impl ThemeEditorState {
    pub fn new(colors: ThemeColors) -> Self {
        let base = if colors.is_dark() {
            ThemeBase::Dark
        } else {
            ThemeBase::Light
        };
        Self {
            original_file: None,
            name: String::new(),
            base,
            colors,
            error: None,
        }
    }

    pub fn edit(file_name: &str, colors: ThemeColors) -> Self {
        let base = if colors.is_dark() {
            ThemeBase::Dark
        } else {
            ThemeBase::Light
        };
        Self {
            original_file: Some(file_name.to_owned()),
            name: file_name
                .strip_suffix(".toml")
                .unwrap_or(file_name)
                .to_owned(),
            base,
            colors,
            error: None,
        }
    }
}

fn name_field(ui: &mut Ui, name: &mut String, colors: ThemeColors) -> Response {
    Frame::NONE
        .fill(colors.background)
        .stroke(Stroke::new(1.0, colors.line))
        .inner_margin(Margin::same(8))
        .corner_radius(4)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                TextEdit::singleline(name)
                    .font(body_font())
                    .text_color(colors.text)
                    .hint_text(RichText::new("e.g. Ocean Blue").color(colors.muted))
                    .frame(Frame::NONE)
                    .desired_width(f32::INFINITY),
            )
        })
        .inner
}

fn color_row(ui: &mut Ui, label: &str, color: &mut Color32, chrome: ThemeColors) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(150.0, 28.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).font(body_font()).color(chrome.text));
            },
        );
        let mut rgb = [color.r(), color.g(), color.b()];
        let response = ui.color_edit_button_srgb(&mut rgb);
        if response.changed() {
            *color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        }
        ui.label(
            RichText::new(theme::hex_color(*color))
                .font(small_font())
                .color(chrome.muted),
        );
    });
}

fn preview(ui: &mut Ui, colors: &ThemeColors) {
    Frame::NONE
        .fill(colors.background)
        .stroke(Stroke::new(1.0, colors.line))
        .inner_margin(Margin::same(14))
        .corner_radius(6)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            ui.label(
                RichText::new("Mon 4")
                    .font(small_font())
                    .color(colors.today),
            );
            ui.label(
                RichText::new("Week of Jan 4")
                    .font(body_font())
                    .color(colors.text),
            );
            ui.add_space(2.0);
            Frame::NONE
                .fill(mix(colors.background, colors.selected, 0.16))
                .stroke(Stroke::new(1.0, colors.selected))
                .inner_margin(Margin::same(8))
                .corner_radius(4)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Selected task")
                            .font(body_font())
                            .color(colors.selected),
                    );
                });
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), Sense::hover());
                ui.painter().rect(
                    rect,
                    2.0,
                    colors.background,
                    Stroke::new(1.0, colors.line),
                    StrokeKind::Inside,
                );
                ui.label(
                    RichText::new("Plan the week")
                        .font(body_font())
                        .color(colors.text),
                );
            });
            ui.label(
                RichText::new("Muted note or hint")
                    .font(small_font())
                    .color(colors.muted),
            );
            divider(ui, *colors);
            ui.label(
                RichText::new("Overdue task notice")
                    .font(small_font())
                    .color(colors.notice),
            );
            ui.label(
                RichText::new("Couldn't save that change")
                    .font(small_font())
                    .color(colors.danger),
            );
        });
}

pub fn show_theme_editor(
    ui: &mut egui::Ui,
    state: &mut UiState,
    view: &View,
    events: &mut Vec<UiEvent>,
) {
    if state.theme_editor.is_none() {
        return;
    }
    let colors = view.colors;
    let frame = Frame::NONE
        .fill(colors.background)
        .stroke(Stroke::new(1.0, colors.line))
        .inner_margin(Margin::same(24))
        .corner_radius(8);
    let backdrop = Color32::from_black_alpha(if colors.is_dark() { 150 } else { 70 });
    let max_body_height = (ui.ctx().content_rect().height() - 180.0).clamp(260.0, 520.0);
    let mut save_clicked = false;
    let mut cancel_clicked = false;

    let response = {
        let Some(editor) = state.theme_editor.as_mut() else {
            return;
        };
        let editing = editor.original_file.is_some();

        Modal::new(crate::ui::theme_editor_modal_id())
            .backdrop_color(backdrop)
            .frame(frame)
            .show(ui.ctx(), |ui| {
                ui.set_width(720.0);
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);

                ui.label(
                    RichText::new(if editing {
                        "Edit theme"
                    } else {
                        "Create a theme"
                    })
                    .font(title_font())
                    .color(colors.text),
                );
                helper_text(
                    ui,
                    "Choose colors for your planner. Your theme is saved in the themes folder as a normal .toml file.",
                    colors,
                );
                ui.add_space(8.0);
                divider(ui, colors);
                ui.add_space(8.0);

                egui::ScrollArea::vertical()
                    .max_height(max_body_height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 16.0;
                            ui.vertical(|ui| {
                                ui.set_width(370.0);
                                card(ui, "Theme", colors, |ui| {
                                    field_label(ui, "Name", colors);
                                    let name_response =
                                        name_field(ui, &mut editor.name, colors);
                                    if name_response.changed() {
                                        editor.error = None;
                                    }
                                    let name_hint = match theme::theme_file_name(&editor.name) {
                                        Ok(file_name) => {
                                            format!("Will be saved as {file_name}.")
                                        }
                                        Err(_) if editor.name.trim().is_empty() => {
                                            "Try a simple name like Ocean Blue.".to_owned()
                                        }
                                        Err(error) => error,
                                    };
                                    helper_text(ui, &name_hint, colors);
                                    ui.add_space(4.0);
                                    field_label(ui, "Start from", colors);
                                    ui.horizontal(|ui| {
                                        for base in [ThemeBase::Light, ThemeBase::Dark] {
                                            if pill(
                                                ui,
                                                base.label(),
                                                editor.base == base,
                                                colors,
                                            )
                                            .clicked()
                                                && editor.base != base
                                            {
                                                editor.base = base;
                                                editor.colors = base.colors();
                                                editor.error = None;
                                            }
                                        }
                                    });
                                    helper_text(
                                        ui,
                                        "Picking a base resets the colors to that preset.",
                                        colors,
                                    );
                                    ui.add_space(4.0);
                                    field_label(ui, "Colors", colors);
                                    helper_text(ui, "Click a swatch to adjust its color.", colors);
                                    color_row(
                                        ui,
                                        "Background",
                                        &mut editor.colors.background,
                                        colors,
                                    );
                                    color_row(
                                        ui,
                                        "Main text",
                                        &mut editor.colors.text,
                                        colors,
                                    );
                                    color_row(
                                        ui,
                                        "Secondary text",
                                        &mut editor.colors.muted,
                                        colors,
                                    );
                                    color_row(
                                        ui,
                                        "Lines & borders",
                                        &mut editor.colors.line,
                                        colors,
                                    );
                                    color_row(
                                        ui,
                                        "Today highlight",
                                        &mut editor.colors.today,
                                        colors,
                                    );
                                    color_row(
                                        ui,
                                        "Selection & focus",
                                        &mut editor.colors.selected,
                                        colors,
                                    );
                                    color_row(
                                        ui,
                                        "Warnings & notices",
                                        &mut editor.colors.notice,
                                        colors,
                                    );
                                    color_row(
                                        ui,
                                        "Errors",
                                        &mut editor.colors.danger,
                                        colors,
                                    );
                                });
                            });
                            ui.vertical(|ui| {
                                ui.set_width(286.0);
                                card(ui, "Preview", colors, |ui| {
                                    preview(ui, &editor.colors);
                                });
                            });
                        });
                    });

                if let Some(error) = &editor.error {
                    ui.add_space(4.0);
                    ui.add(
                        Label::new(
                            RichText::new(error)
                                .font(body_font())
                                .color(colors.danger),
                        )
                        .wrap(),
                    );
                }

                ui.add_space(8.0);
                divider(ui, colors);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    helper_text(
                        ui,
                        if editing {
                            "Saving updates this theme file."
                        } else {
                            "You can edit the saved .toml file later too."
                        },
                        colors,
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if action_button(ui, "Save theme", true, colors).clicked() {
                            save_clicked = true;
                        }
                        if action_button(ui, "Cancel", false, colors).clicked() {
                            cancel_clicked = true;
                        }
                    });
                });
            })
    };

    if cancel_clicked || response.should_close() {
        state.theme_editor = None;
        return;
    }
    if !save_clicked {
        return;
    }

    let mut saved_file = None;
    if let Some(editor) = state.theme_editor.as_mut() {
        match theme::theme_file_name(&editor.name) {
            Ok(file_name) => {
                let conflicts = match editor.original_file.as_deref() {
                    Some(old) if old == file_name => false,
                    _ => view.themes_dir.join(&file_name).exists(),
                };
                if conflicts {
                    editor.error = Some(format!(
                        "A theme named \"{}\" already exists. Pick another name.",
                        file_name.trim_end_matches(".toml")
                    ));
                } else {
                    match theme::save_theme_file(
                        view.themes_dir,
                        &file_name,
                        editor.base,
                        &editor.colors,
                    ) {
                        Ok(()) => {
                            if let Some(old) = editor.original_file.as_deref()
                                && old != file_name
                            {
                                let _ = fs::remove_file(view.themes_dir.join(old));
                            }
                            editor.error = None;
                            saved_file = Some(file_name);
                        }
                        Err(error) => {
                            editor.error = Some(format!("Couldn't save the theme: {error}"));
                        }
                    }
                }
            }
            Err(error) => editor.error = Some(error),
        }
    }

    if let Some(file_name) = saved_file {
        events.push(UiEvent::SetTheme(ThemeChoice::Custom(file_name)));
        state.theme_editor = None;
    }
}
