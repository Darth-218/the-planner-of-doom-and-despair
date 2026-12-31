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
    let left = rect.left();
    let right = rect.right();

    let dates = view.viewed_dates();
    let range = dates::format_week_range(dates[0]);

    let prev = label_button(
        ui,
        egui::pos2(left, top),
        "hdr_prev",
        "<",
        colors.text,
        colors.selected,
    );
    if prev.clicked() {
        events.push(UiEvent::ShiftWeek(-1));
    }
    let prev_w = text_width(ui, "<");

    let range_x = left + prev_w + 12.0;
    paint_text(ui.painter(), egui::pos2(range_x, top), &range, colors.text);
    let range_w = text_width(ui, &range);

    let next_x = range_x + range_w + 12.0;
    let next = label_button(
        ui,
        egui::pos2(next_x, top),
        "hdr_next",
        ">",
        colors.text,
        colors.selected,
    );
    if next.clicked() {
        events.push(UiEvent::ShiftWeek(1));
    }
    let next_w = text_width(ui, ">");

    let today_x = next_x + next_w + 24.0;
    let today = label_button(
        ui,
        egui::pos2(today_x, top),
        "hdr_today",
        "Today",
        colors.text,
        colors.selected,
    );
    if today.clicked() {
        events.push(UiEvent::Today);
    }

    let settings_label = "Settings";
    let settings_w = text_width(ui, settings_label);
    let settings_x = right - settings_w;
    let settings = label_button(
        ui,
        egui::pos2(settings_x, top),
        "hdr_settings",
        settings_label,
        colors.text,
        colors.selected,
    );
    state.settings_anchor = Some(settings.rect);
    if settings.clicked() {
        let id = crate::ui::settings_popup_id();
        if egui::Popup::is_id_open(ui.ctx(), id) {
            egui::Popup::close_id(ui.ctx(), id);
        } else {
            egui::Popup::open_id(ui.ctx(), id);
        }
    }

    let cal_label = "Calendar";
    let cal_w = text_width(ui, cal_label);
    let cal_x = settings_x - 24.0 - cal_w;
    let cal = label_button(
        ui,
        egui::pos2(cal_x, top),
        "hdr_calendar",
        cal_label,
        colors.text,
        colors.selected,
    );
    state.calendar_anchor = Some(cal.rect);
    if cal.clicked() {
        events.push(UiEvent::OpenCalendar);
    }

    let _ = state;
}
