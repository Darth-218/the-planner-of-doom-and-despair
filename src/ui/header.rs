use eframe::egui::{self, Rect, Ui};

use crate::dates;
use crate::ui::{UiEvent, UiState, View, label_button, paint_text, text_width};

pub fn show_header(
    ui: &mut Ui,
    rect: Rect,
    state: &mut UiState,
    view: &View,
    events: &mut Vec<UiEvent>,
) {
    let colors = view.colors;
    let top = rect.top();

    let dates = view.viewed_dates();
    let range = dates::format_week_range(dates[0]);
    let prev_w = text_width(ui, "<");
    let range_w = text_width(ui, &range);
    let next_w = text_width(ui, ">");
    let today_w = text_width(ui, "Today");
    let cal_label = "Calendar";
    let cal_w = text_width(ui, cal_label);
    let settings_label = "Settings";
    let settings_w = text_width(ui, settings_label);

    let gap = 12.0;
    let group_gap = 24.0;
    let total_w = prev_w
        + gap
        + range_w
        + gap
        + next_w
        + group_gap
        + today_w
        + group_gap
        + cal_w
        + group_gap
        + settings_w;
    let mut x = rect.center().x - total_w / 2.0;

    let prev = label_button(
        ui,
        egui::pos2(x, top),
        "hdr_prev",
        "<",
        colors.text,
        colors.selected,
    );
    if prev.clicked() {
        events.push(UiEvent::ShiftWeek(-1));
    }
    x += prev_w + gap;

    paint_text(ui.painter(), egui::pos2(x, top), &range, colors.text);
    x += range_w + gap;

    let next = label_button(
        ui,
        egui::pos2(x, top),
        "hdr_next",
        ">",
        colors.text,
        colors.selected,
    );
    if next.clicked() {
        events.push(UiEvent::ShiftWeek(1));
    }
    x += next_w + group_gap;

    let today = label_button(
        ui,
        egui::pos2(x, top),
        "hdr_today",
        "Today",
        colors.text,
        colors.selected,
    );
    if today.clicked() {
        events.push(UiEvent::Today);
    }
    x += today_w + group_gap;

    let cal = label_button(
        ui,
        egui::pos2(x, top),
        "hdr_calendar",
        cal_label,
        colors.text,
        colors.selected,
    );
    state.calendar_anchor = Some(cal.rect);
    if cal.clicked() {
        events.push(UiEvent::OpenCalendar);
    }
    x += cal_w + group_gap;

    let settings = label_button(
        ui,
        egui::pos2(x, top),
        "hdr_settings",
        settings_label,
        colors.text,
        colors.selected,
    );
    if settings.clicked() {
        state.settings_open = !state.settings_open;
        if state.settings_open {
            egui::Popup::close_all(ui.ctx());
            if let Some(id) = ui.ctx().memory(|m| m.focused()) {
                ui.ctx().memory_mut(|m| m.surrender_focus(id));
            }
        }
    }

    let _ = state;
}
