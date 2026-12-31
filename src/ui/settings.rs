use chrono::Weekday;
use eframe::egui::{
    self, Frame, LayerId, Margin, Order, Popup, PopupCloseBehavior, RichText, Stroke,
};

use crate::dates;
use crate::settings::{
    BackupInterval, GRID_MARGIN_STEP, InputTarget, MAX_GRID_MARGIN, ThemeChoice,
};
use crate::ui::theme::list_theme_files;
use crate::ui::{UiEvent, UiState, View, flat_button, font};

fn choice(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    colors: crate::ui::theme::ThemeColors,
) -> bool {
    let base = if selected {
        colors.selected
    } else {
        colors.text
    };
    flat_button(ui, label, base, colors.selected).clicked()
}

pub fn show_settings(
    ui: &mut egui::Ui,
    state: &mut UiState,
    view: &View,
    events: &mut Vec<UiEvent>,
) {
    let popup_id = crate::ui::settings_popup_id();
    if !Popup::is_id_open(ui.ctx(), popup_id) {
        return;
    }
    let colors = view.colors;
    let anchor = state
        .settings_anchor
        .unwrap_or_else(|| egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1.0, 1.0)));
    let frame = Frame::NONE
        .fill(colors.background)
        .stroke(Stroke::new(1.0, colors.line))
        .inner_margin(Margin::same(10))
        .corner_radius(0)
        .shadow(egui::Shadow::NONE);

    let _ = Popup::new(
        popup_id,
        ui.ctx().clone(),
        anchor,
        LayerId::new(Order::Foreground, popup_id),
    )
    .open_memory(None)
    .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
    .frame(frame)
    .gap(4.0)
    .show(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        ui.set_min_width(380.0);
        let label = |ui: &mut egui::Ui, text: &str| {
            ui.label(RichText::new(text).font(font()).color(colors.text));
        };

        label(ui, "Week starts on");
        ui.horizontal(|ui| {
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
                if choice(ui, name, view.settings.week_start == day, colors) {
                    events.push(UiEvent::SetWeekStart(day));
                }
            }
        });

        label(ui, "Input bar adds to");
        ui.horizontal(|ui| {
            if choice(
                ui,
                "Inbox",
                view.settings.input_target == InputTarget::Inbox,
                colors,
            ) {
                events.push(UiEvent::SetInputTarget(InputTarget::Inbox));
            }
            if choice(
                ui,
                "Today",
                view.settings.input_target == InputTarget::Today,
                colors,
            ) {
                events.push(UiEvent::SetInputTarget(InputTarget::Today));
            }
        });

        label(ui, "Theme");
        ui.horizontal_wrapped(|ui| {
            let choices: Vec<(ThemeChoice, String)> = vec![
                (ThemeChoice::Default, "Default".to_owned()),
                (ThemeChoice::DefaultLight, "Default Light".to_owned()),
                (ThemeChoice::DefaultDark, "Default Dark".to_owned()),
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
                if choice(ui, &name, selected, colors) {
                    events.push(UiEvent::SetTheme(choice_value.clone()));
                }
            }
        });

        label(ui, "Data folder");
        ui.label(
            RichText::new(view.data_folder_display())
                .font(font())
                .color(colors.muted),
        );
        if flat_button(ui, "Change folder…", colors.text, colors.selected).clicked() {
            events.push(UiEvent::PickDataFolder);
        }

        label(ui, "Back up every");
        ui.horizontal(|ui| {
            for interval in BackupInterval::ALL {
                if choice(
                    ui,
                    interval.label(),
                    view.settings.backup_interval == interval,
                    colors,
                ) {
                    events.push(UiEvent::SetBackupInterval(interval));
                }
            }
        });

        ui.horizontal(|ui| {
            label(ui, "Backups to keep");
            if choice(ui, "-", false, colors) {
                events.push(UiEvent::SetBackupsKeep(
                    view.settings.backups_to_keep.saturating_sub(1).max(1) as usize,
                ));
            }
            ui.label(
                RichText::new(view.settings.backups_to_keep.to_string())
                    .font(font())
                    .color(colors.text),
            );
            if choice(ui, "+", false, colors) {
                events.push(UiEvent::SetBackupsKeep(
                    (view.settings.backups_to_keep + 1).min(100) as usize,
                ));
            }
        });

        let mut margin_row =
            |ui: &mut egui::Ui, label_text: &str, value: u32, set: fn(u32) -> UiEvent| {
                ui.horizontal(|ui| {
                    label(ui, label_text);
                    if choice(ui, "-", false, colors) {
                        events.push(set(value.saturating_sub(GRID_MARGIN_STEP)));
                    }
                    ui.label(
                        RichText::new(format!("{value} px"))
                            .font(font())
                            .color(colors.text),
                    );
                    if choice(ui, "+", false, colors) {
                        events.push(set((value + GRID_MARGIN_STEP).min(MAX_GRID_MARGIN)));
                    }
                });
            };
        margin_row(
            ui,
            "Grid horizontal margin",
            view.settings.grid_margin_horizontal,
            UiEvent::SetGridMarginHorizontal,
        );
        margin_row(
            ui,
            "Grid vertical margin",
            view.settings.grid_margin_vertical,
            UiEvent::SetGridMarginVertical,
        );
    });
}
