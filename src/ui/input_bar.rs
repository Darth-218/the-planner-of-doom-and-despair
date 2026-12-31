use eframe::egui::{self, Align, Frame, Key, Layout, Margin, RichText, TextEdit, UiBuilder};

use crate::dates;
use crate::model::sanitize_title_input;
use crate::settings::InputTarget;
use crate::ui::{
    CellId, Selection, UiEvent, UiState, View, font, input_bar_id, paint_text, text_width,
};

pub fn show_input_bar(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    state: &mut UiState,
    view: &View,
    events: &mut Vec<UiEvent>,
) {
    let colors = view.colors;
    let id = input_bar_id();
    let focused = ui.memory(|m| m.has_focus(id));
    let selected_day = match state.selection {
        Some(Selection::Cell(CellId::Date(date))) => Some(date),
        Some(Selection::Task(task_id)) => {
            view.store.find(task_id).and_then(|task| task.assigned_date)
        }
        _ => None,
    };
    let default_cell = selected_day
        .map(CellId::Date)
        .unwrap_or_else(|| view.default_add_cell());
    let target_label = if let Some(date) = selected_day {
        format!("Add to {}", dates::format_day_short(date))
    } else {
        match view.settings.input_target {
            InputTarget::Inbox => "Add to Inbox".to_owned(),
            InputTarget::Today => "Add to Today".to_owned(),
        }
    };
    let prompt = "> ";
    let prompt_w = text_width(ui, prompt);
    let prompt_color = if focused {
        colors.selected
    } else {
        colors.muted
    };
    paint_text(ui.painter(), rect.left_top(), ">", prompt_color);
    let prompt_rect =
        egui::Rect::from_min_size(rect.left_top(), egui::vec2(prompt_w, rect.height()));
    let prompt_resp = ui.interact(
        prompt_rect,
        egui::Id::unique("planner_input_prompt"),
        egui::Sense::click(),
    );
    if prompt_resp.clicked() {
        ui.memory_mut(|m| m.request_focus(id));
    }
    let field_rect =
        egui::Rect::from_min_max(egui::pos2(rect.left() + prompt_w, rect.top()), rect.max);
    let width = field_rect.width();
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(field_rect)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            let resp = TextEdit::singleline(&mut state.input_buffer)
                .id(id)
                .hint_text(RichText::new(target_label).color(colors.muted))
                .font(font())
                .text_color(if focused {
                    colors.selected
                } else {
                    colors.text
                })
                .frame(Frame::NONE)
                .margin(Margin::ZERO)
                .desired_width(width)
                .show(ui);
            let response = resp.response;
            let enter = ui.input(|i| i.key_pressed(Key::Enter));
            let command = ui.input(|i| i.modifiers.command);
            let submit = enter
                && ((!command && response.lost_focus())
                    || (command && (response.has_focus() || response.lost_focus())));
            if submit {
                let title = sanitize_title_input(&state.input_buffer);
                let normalized = crate::model::normalize_title(&title);
                if !normalized.is_empty() {
                    let cell = if command {
                        view.other_add_cell()
                    } else {
                        default_cell
                    };
                    events.push(UiEvent::AddQuick {
                        title: normalized,
                        cell,
                    });
                    state.input_buffer.clear();
                } else {
                    state.input_buffer.clear();
                }
                ui.memory_mut(|m| m.request_focus(id));
            }
            state.input_buffer = sanitize_title_input(&state.input_buffer);
        },
    );
}
