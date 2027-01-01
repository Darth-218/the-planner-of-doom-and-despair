use chrono::Weekday;
use eframe::egui::{
    self, Align, Color32, CursorIcon, FontFamily, FontId, Frame, Label, Layout, Margin, Modal,
    Response, RichText, Sense, Stroke, StrokeKind, Ui,
};

use crate::dates;
use crate::settings::{
    BackupInterval, GRID_MARGIN_STEP, InputTarget, MAX_GRID_MARGIN, MIN_GRID_MARGIN, ThemeChoice,
};
use crate::ui::theme::{ThemeColors, list_theme_files};
use crate::ui::theme_editor::ThemeEditorState;
use crate::ui::{UiEvent, UiState, View};

pub(crate) fn body_font() -> FontId {
    FontId::new(14.0, FontFamily::Monospace)
}

pub(crate) fn small_font() -> FontId {
    FontId::new(12.0, FontFamily::Monospace)
}

fn section_font() -> FontId {
    FontId::new(15.0, FontFamily::Monospace)
}

pub(crate) fn title_font() -> FontId {
    FontId::new(22.0, FontFamily::Monospace)
}

pub(crate) fn mix(a: Color32, b: Color32, amount: f32) -> Color32 {
    let amount = amount.clamp(0.0, 1.0);
    let blend = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * amount).round() as u8;
    Color32::from_rgb(
        blend(a.r(), b.r()),
        blend(a.g(), b.g()),
        blend(a.b(), b.b()),
    )
}

pub(crate) fn field_label(ui: &mut Ui, text: &str, colors: ThemeColors) {
    ui.label(RichText::new(text).font(body_font()).color(colors.text));
}

pub(crate) fn helper_text(ui: &mut Ui, text: &str, colors: ThemeColors) {
    ui.add(Label::new(RichText::new(text).font(small_font()).color(colors.muted)).wrap());
}

pub(crate) fn pill(ui: &mut Ui, label: &str, selected: bool, colors: ThemeColors) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), body_font(), colors.text);
    let size = galley.size() + egui::vec2(14.0, 8.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let hovered = response.hovered();
    let fill = if selected {
        mix(colors.background, colors.selected, 0.18)
    } else if hovered {
        mix(colors.background, colors.line, 0.35)
    } else {
        colors.background
    };
    let stroke = if selected || hovered {
        Stroke::new(1.0, colors.selected)
    } else {
        Stroke::new(1.0, colors.line)
    };
    ui.painter()
        .rect(rect, 4.0, fill, stroke, StrokeKind::Inside);
    let text_color = if selected {
        colors.selected
    } else {
        colors.text
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), body_font(), text_color);
    let pos = rect.min + (rect.size() - galley.size()) / 2.0;
    ui.painter().galley(pos, galley, text_color);
    response
}

pub(crate) fn action_button(
    ui: &mut Ui,
    label: &str,
    primary: bool,
    colors: ThemeColors,
) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), body_font(), colors.text);
    let size = galley.size() + egui::vec2(28.0, 16.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let hovered = response.hovered();
    let fill = if primary {
        if hovered {
            mix(colors.selected, colors.background, 0.15)
        } else {
            colors.selected
        }
    } else if hovered {
        mix(colors.background, colors.line, 0.35)
    } else {
        colors.background
    };
    let stroke = if primary || hovered {
        Stroke::new(1.0, colors.selected)
    } else {
        Stroke::new(1.0, colors.line)
    };
    let text_color = if primary {
        colors.background
    } else {
        colors.text
    };
    ui.painter()
        .rect(rect, 4.0, fill, stroke, StrokeKind::Inside);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), body_font(), text_color);
    let pos = rect.min + (rect.size() - galley.size()) / 2.0;
    ui.painter().galley(pos, galley, text_color);
    response
}

fn step_button(ui: &mut Ui, label: &str, enabled: bool, colors: ThemeColors) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), sense);
    let response = if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    };
    let hovered = enabled && response.hovered();
    let fill = if hovered {
        mix(colors.background, colors.line, 0.35)
    } else {
        colors.background
    };
    let stroke = if hovered {
        Stroke::new(1.0, colors.selected)
    } else {
        Stroke::new(1.0, colors.line)
    };
    let text_color = if !enabled {
        colors.muted
    } else if hovered {
        colors.selected
    } else {
        colors.text
    };
    ui.painter()
        .rect(rect, 4.0, fill, stroke, StrokeKind::Inside);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), body_font(), text_color);
    let pos = rect.min + (rect.size() - galley.size()) / 2.0;
    ui.painter().galley(pos, galley, text_color);
    response
}

pub(crate) fn card(ui: &mut Ui, title: &str, colors: ThemeColors, contents: impl FnOnce(&mut Ui)) {
    let fill = mix(colors.background, colors.line, 0.22);
    Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.0, colors.line))
        .inner_margin(Margin::same(16))
        .corner_radius(6)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
            ui.label(RichText::new(title).font(section_font()).color(colors.text));
            ui.add_space(2.0);
            contents(ui);
        });
}

pub(crate) fn divider(ui: &mut Ui, colors: ThemeColors) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, colors.line);
}

fn stepper_row(
    ui: &mut Ui,
    label: &str,
    value: String,
    can_decrease: bool,
    can_increase: bool,
    colors: ThemeColors,
) -> (bool, bool) {
    let mut decreased = false;
    let mut increased = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(body_font()).color(colors.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let plus = step_button(ui, "+", can_increase, colors);
            ui.add_space(4.0);
            ui.label(RichText::new(value).font(body_font()).color(colors.text));
            ui.add_space(4.0);
            let minus = step_button(ui, "-", can_decrease, colors);
            increased = plus.clicked();
            decreased = minus.clicked();
        });
    });
    (decreased, increased)
}

fn path_box(ui: &mut Ui, path: &str, colors: ThemeColors) {
    Frame::NONE
        .fill(colors.background)
        .stroke(Stroke::new(1.0, colors.line))
        .inner_margin(Margin::same(10))
        .corner_radius(4)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(Label::new(RichText::new(path).font(small_font()).color(colors.muted)).wrap());
        });
}

pub fn show_settings(
    ui: &mut egui::Ui,
    state: &mut UiState,
    view: &View,
    events: &mut Vec<UiEvent>,
) {
    if !state.settings_open || state.theme_editor.is_some() {
        return;
    }
    let colors = view.colors;
    let frame = Frame::NONE
        .fill(colors.background)
        .stroke(Stroke::new(1.0, colors.line))
        .inner_margin(Margin::same(24))
        .corner_radius(8);
    let backdrop = Color32::from_black_alpha(if colors.is_dark() { 150 } else { 70 });
    let mut done = false;
    let max_body_height = (ui.ctx().content_rect().height() - 180.0).clamp(260.0, 520.0);

    let response = Modal::new(crate::ui::settings_modal_id())
        .backdrop_color(backdrop)
        .frame(frame)
        .show(ui.ctx(), |ui| {
            ui.set_width(700.0);
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);

            ui.label(RichText::new("Settings").font(title_font()).color(colors.text));
            helper_text(ui, "Make the planner work the way you like.", colors);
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
                            ui.set_width(340.0);
                            card(ui, "Planner", colors, |ui| {
                                field_label(ui, "Week starts on", colors);
                                ui.scope(|ui| {
                                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 6.0);
                                    ui.horizontal_wrapped(|ui| {
                                        let days = [
                                            Weekday::Mon,
                                            Weekday::Tue,
                                            Weekday::Wed,
                                            Weekday::Thu,
                                            Weekday::Fri,
                                            Weekday::Sat,
                                            Weekday::Sun,
                                        ];
                                        for day in days {
                                            let name = dates::weekday_short(day);
                                            if pill(
                                                ui,
                                                name,
                                                view.settings.week_start == day,
                                                colors,
                                            )
                                            .clicked()
                                            {
                                                events.push(UiEvent::SetWeekStart(day));
                                            }
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                                field_label(ui, "Quick add goes to", colors);
                                helper_text(ui, "Where new tasks from the top bar are saved.", colors);
                                ui.horizontal(|ui| {
                                    if pill(
                                        ui,
                                        "Inbox",
                                        view.settings.input_target == InputTarget::Inbox,
                                        colors,
                                    )
                                    .clicked()
                                    {
                                        events.push(UiEvent::SetInputTarget(InputTarget::Inbox));
                                    }
                                    if pill(
                                        ui,
                                        "Today",
                                        view.settings.input_target == InputTarget::Today,
                                        colors,
                                    )
                                    .clicked()
                                    {
                                        events.push(UiEvent::SetInputTarget(InputTarget::Today));
                                    }
                                });
                            });
                            ui.add_space(12.0);
                            card(ui, "Appearance", colors, |ui| {
                                field_label(ui, "Theme", colors);
                                helper_text(
                                    ui,
                                    "System follows your computer's light or dark mode. Custom themes are saved as editable .toml files in your themes folder.",
                                    colors,
                                );
                                ui.scope(|ui| {
                                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                    ui.horizontal_wrapped(|ui| {
                                        let choices: Vec<(ThemeChoice, String)> = vec![
                                            (ThemeChoice::Default, "System".to_owned()),
                                            (ThemeChoice::DefaultLight, "Light".to_owned()),
                                            (ThemeChoice::DefaultDark, "Dark".to_owned()),
                                        ]
                                        .into_iter()
                                        .chain(
                                            list_theme_files(view.themes_dir)
                                                .into_iter()
                                                .map(|name| (ThemeChoice::Custom(name.clone()), name)),
                                        )
                                        .collect();
                                        for (choice_value, name) in choices {
                                            let selected = view.settings.theme == choice_value;
                                            if pill(ui, &name, selected, colors).clicked() {
                                                events.push(UiEvent::SetTheme(choice_value));
                                            }
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if action_button(ui, "New theme…", false, colors).clicked() {
                                        state.theme_editor =
                                            Some(ThemeEditorState::new(view.colors));
                                    }
                                    if let ThemeChoice::Custom(file_name) = &view.settings.theme
                                        && action_button(ui, "Edit theme…", false, colors).clicked()
                                    {
                                        state.theme_editor = Some(ThemeEditorState::edit(
                                            file_name,
                                            view.colors,
                                        ));
                                    }
                                });
                            });
                        });
                        ui.vertical(|ui| {
                            ui.set_width(340.0);
                            card(ui, "Data & backups", colors, |ui| {
                                field_label(ui, "Data folder", colors);
                                path_box(ui, &view.data_folder_display(), colors);
                                if action_button(ui, "Change folder…", false, colors).clicked() {
                                    events.push(UiEvent::PickDataFolder);
                                }
                                helper_text(ui, "Tasks and backups are saved here.", colors);
                                ui.add_space(4.0);
                                field_label(ui, "Save a backup every", colors);
                                ui.scope(|ui| {
                                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 6.0);
                                    ui.horizontal_wrapped(|ui| {
                                        for interval in BackupInterval::ALL {
                                            if pill(
                                                ui,
                                                interval.label(),
                                                view.settings.backup_interval == interval,
                                                colors,
                                            )
                                            .clicked()
                                            {
                                                events.push(UiEvent::SetBackupInterval(interval));
                                            }
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                                let keep = view.settings.backups_to_keep;
                                let (decreased, increased) = stepper_row(
                                    ui,
                                    "Backups to keep",
                                    keep.to_string(),
                                    keep > 1,
                                    keep < 100,
                                    colors,
                                );
                                if decreased {
                                    events.push(UiEvent::SetBackupsKeep(
                                        keep.saturating_sub(1).max(1) as usize,
                                    ));
                                }
                                if increased {
                                    events.push(UiEvent::SetBackupsKeep(
                                        (keep + 1).min(100) as usize,
                                    ));
                                }
                                helper_text(ui, "Older backups are removed automatically.", colors);
                            });
                            ui.add_space(12.0);
                            card(ui, "Layout", colors, |ui| {
                                field_label(ui, "Grid spacing", colors);
                                helper_text(ui, "Adds breathing room around the weekly grid.", colors);
                                let horizontal = view.settings.grid_margin_horizontal;
                                let (decreased, increased) = stepper_row(
                                    ui,
                                    "Sides",
                                    format!("{horizontal} px"),
                                    horizontal > MIN_GRID_MARGIN,
                                    horizontal < MAX_GRID_MARGIN,
                                    colors,
                                );
                                if decreased {
                                    events.push(UiEvent::SetGridMarginHorizontal(
                                        horizontal.saturating_sub(GRID_MARGIN_STEP),
                                    ));
                                }
                                if increased {
                                    events.push(UiEvent::SetGridMarginHorizontal(
                                        (horizontal + GRID_MARGIN_STEP).min(MAX_GRID_MARGIN),
                                    ));
                                }
                                let vertical = view.settings.grid_margin_vertical;
                                let (decreased, increased) = stepper_row(
                                    ui,
                                    "Top & bottom",
                                    format!("{vertical} px"),
                                    vertical > MIN_GRID_MARGIN,
                                    vertical < MAX_GRID_MARGIN,
                                    colors,
                                );
                                if decreased {
                                    events.push(UiEvent::SetGridMarginVertical(
                                        vertical.saturating_sub(GRID_MARGIN_STEP),
                                    ));
                                }
                                if increased {
                                    events.push(UiEvent::SetGridMarginVertical(
                                        (vertical + GRID_MARGIN_STEP).min(MAX_GRID_MARGIN),
                                    ));
                                }
                            });
                        });
                    });
                });

            ui.add_space(8.0);
            divider(ui, colors);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                helper_text(ui, "Changes are saved automatically.", colors);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if action_button(ui, "Done", true, colors).clicked() {
                        done = true;
                    }
                });
            });
        });

    if done || response.should_close() {
        state.settings_open = false;
    }
}
