use chrono::{Datelike, NaiveDate};
use eframe::egui::{
    self, Frame, Id, Key, LayerId, Margin, Modifiers, Order, Popup, PopupCloseBehavior, Rect,
    Sense, Stroke,
};

use crate::dates;
use crate::ui::{UiEvent, UiState, View, font, label_button, line_height, paint_text, text_width};

pub fn open_state(
    ctx: &egui::Context,
    state: &mut UiState,
    week_start: chrono::Weekday,
    viewed_focus: NaiveDate,
    move_task: Option<uuid::Uuid>,
) {
    let first = dates::week_start_date(viewed_focus, week_start);
    state.calendar = Some(crate::ui::CalendarState {
        year: first.year(),
        month: first.month(),
        focus_day: viewed_focus,
        move_task,
    });
    Popup::close_all(ctx);
    Popup::open_id(ctx, crate::ui::calendar_popup_id());
}

fn pick(
    ctx: &egui::Context,
    state: &mut UiState,
    date: NaiveDate,
    move_task: Option<uuid::Uuid>,
    events: &mut Vec<UiEvent>,
) {
    state.calendar = None;
    Popup::close_id(ctx, crate::ui::calendar_popup_id());
    match move_task {
        Some(id) => events.push(UiEvent::MoveToDate {
            id,
            date: Some(date),
        }),
        None => events.push(UiEvent::ShowWeek(date)),
    }
}

pub fn show_calendar(
    ui: &mut egui::Ui,
    state: &mut UiState,
    view: &View,
    events: &mut Vec<UiEvent>,
) {
    let ctx = ui.ctx().clone();
    let popup_id = crate::ui::calendar_popup_id();
    if !Popup::is_id_open(&ctx, popup_id) {
        state.calendar = None;
        return;
    }
    let Some(mut cal) = state.calendar.clone() else {
        return;
    };
    let colors = view.colors;

    let mut focus_changed = false;
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) {
        cal.focus_day -= chrono::Duration::days(1);
        focus_changed = true;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) {
        cal.focus_day += chrono::Duration::days(1);
        focus_changed = true;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
        cal.focus_day -= chrono::Duration::days(7);
        focus_changed = true;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
        cal.focus_day += chrono::Duration::days(7);
        focus_changed = true;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::PageUp)) {
        cal.focus_day = dates::shift_month_date(cal.focus_day, -1);
        focus_changed = true;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::PageDown)) {
        cal.focus_day = dates::shift_month_date(cal.focus_day, 1);
        focus_changed = true;
    }
    if focus_changed {
        cal.year = cal.focus_day.year();
        cal.month = cal.focus_day.month();
        state.calendar = Some(cal.clone());
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
        let date = cal.focus_day;
        pick(&ctx, state, date, cal.move_task, events);
        return;
    }

    let anchor = state
        .calendar_anchor
        .unwrap_or_else(|| Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1.0, 1.0)));
    let lh = line_height(ui);
    let cell_w = text_width(ui, "00") + 10.0;
    let gap = 4.0;
    let width = 7.0 * cell_w + 6.0 * gap;
    let grid = dates::month_grid(cal.year, cal.month, view.settings.week_start);
    let rows = grid.len() / 7;
    let height = lh + 8.0 + lh + 6.0 + rows as f32 * (lh + 4.0);

    let frame = Frame::NONE
        .fill(colors.background)
        .stroke(Stroke::new(1.0, colors.line))
        .inner_margin(Margin::same(8))
        .corner_radius(0)
        .shadow(egui::Shadow::NONE);

    let _ = Popup::new(
        popup_id,
        ctx.clone(),
        anchor,
        LayerId::new(Order::Foreground, popup_id),
    )
    .open_memory(None)
    .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
    .frame(frame)
    .gap(4.0)
    .show(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
        let painter = ui.painter().clone();
        let mut y = rect.top();
        let prev_month = label_button(
            ui,
            egui::pos2(rect.left(), y),
            "cal_prev_month",
            "<",
            colors.text,
            colors.selected,
        );
        if prev_month.clicked() {
            cal.focus_day = dates::shift_month_date(cal.focus_day, -1);
            cal.year = cal.focus_day.year();
            cal.month = cal.focus_day.month();
            state.calendar = Some(cal.clone());
        }
        let label = dates::month_label(cal.year, cal.month);
        paint_text(
            &painter,
            egui::pos2(rect.left() + line_height(ui) + 6.0, y),
            &label,
            colors.text,
        );
        let label_right = rect.left() + line_height(ui) + 6.0 + text_width(ui, &label);
        let next_month = label_button(
            ui,
            egui::pos2(label_right + 6.0, y),
            "cal_next_month",
            ">",
            colors.text,
            colors.selected,
        );
        if next_month.clicked() {
            cal.focus_day = dates::shift_month_date(cal.focus_day, 1);
            cal.year = cal.focus_day.year();
            cal.month = cal.focus_day.month();
            state.calendar = Some(cal.clone());
        }
        if let Some(task_id) = cal.move_task {
            let label_w = text_width(ui, "Inbox");
            let resp = label_button(
                ui,
                egui::pos2(rect.right() - label_w, y),
                "cal_inbox",
                "Inbox",
                colors.text,
                colors.selected,
            );
            if resp.clicked() {
                state.calendar = None;
                Popup::close_id(ui.ctx(), popup_id);
                events.push(UiEvent::MoveToDate {
                    id: task_id,
                    date: None,
                });
                return;
            }
        }
        y += lh + 8.0;
        for (offset, day) in grid.iter().take(7).enumerate() {
            let name = dates::weekday_short(day.weekday());
            let w = text_width(ui, name);
            let x = rect.left() + offset as f32 * (cell_w + gap);
            paint_text(
                &painter,
                egui::pos2(x + (cell_w - w) / 2.0, y),
                name,
                colors.muted,
            );
        }
        y += lh + 6.0;

        let pointer = ui.ctx().pointer_hover_pos();
        let mut clicked_day: Option<NaiveDate> = None;
        for row in grid.chunks(7) {
            let row_rect =
                Rect::from_min_size(egui::pos2(rect.left(), y), egui::vec2(width, lh + 4.0));
            let row_hovered = pointer.map(|p| row_rect.contains(p)).unwrap_or(false);
            for (col, day) in row.iter().enumerate() {
                let cell_rect = Rect::from_min_size(
                    egui::pos2(rect.left() + col as f32 * (cell_w + gap), y),
                    egui::vec2(cell_w, lh + 4.0),
                );
                let resp = ui.interact(
                    cell_rect,
                    Id::unique(("calendar_day", *day)),
                    Sense::click(),
                );
                let has_incomplete = view
                    .store
                    .tasks
                    .iter()
                    .any(|t| !t.completed && t.assigned_date == Some(*day));
                let is_focus = *day == cal.focus_day;
                let color = if row_hovered || is_focus {
                    colors.selected
                } else if *day == view.today {
                    colors.today
                } else if has_incomplete {
                    colors.notice
                } else if day.month() != cal.month {
                    colors.muted
                } else {
                    colors.text
                };
                let galley = painter.layout_no_wrap(day.day().to_string(), font(), color);
                let pos = egui::pos2(
                    cell_rect.center().x - galley.size().x / 2.0,
                    cell_rect.center().y - galley.size().y / 2.0,
                );
                painter.galley(pos, galley, color);
                if resp.clicked() {
                    clicked_day = Some(*day);
                }
            }
            y += lh + 4.0;
        }
        if let Some(day) = clicked_day {
            pick(ui.ctx(), state, day, cal.move_task, events);
        }
    });
}
