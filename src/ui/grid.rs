use eframe::egui::{self, Rect, Stroke, StrokeKind, Ui};

use crate::action::group_insert_index_to_raw;
use crate::model::Store;
use crate::ui::cell::{CellGeometry, show_cell};
use crate::ui::{CellId, UiEvent, UiState, View, font};

pub fn show_grid(
    ui: &mut Ui,
    rect: Rect,
    state: &mut UiState,
    view: &View,
    events: &mut Vec<UiEvent>,
) {
    let colors = view.colors;
    ui.painter().rect_filled(rect, 0.0, colors.background);
    ui.painter()
        .rect_stroke(rect, 0.0, Stroke::new(1.0, colors.line), StrokeKind::Inside);

    let dates = view.viewed_dates();
    let cells: [CellId; 8] = [
        CellId::Date(dates[0]),
        CellId::Date(dates[1]),
        CellId::Date(dates[2]),
        CellId::Date(dates[3]),
        CellId::Date(dates[4]),
        CellId::Date(dates[5]),
        CellId::Date(dates[6]),
        CellId::Inbox,
    ];
    let col_w = rect.width() / 4.0;
    let row_h = rect.height() / 2.0;
    for i in 1..4 {
        let x = rect.left() + col_w * i as f32;
        ui.painter()
            .vline(x, rect.y_range(), Stroke::new(1.0, colors.line));
    }
    ui.painter().hline(
        rect.x_range(),
        rect.top() + row_h,
        Stroke::new(1.0, colors.line),
    );

    let mut geoms: Vec<CellGeometry> = Vec::with_capacity(8);
    for (idx, cell) in cells.iter().enumerate() {
        let col = idx % 4;
        let row = idx / 4;
        let cell_rect = Rect::from_min_max(
            egui::pos2(
                rect.left() + col_w * col as f32,
                rect.top() + row_h * row as f32,
            ),
            egui::pos2(
                rect.left() + col_w * (col + 1) as f32,
                rect.top() + row_h * (row + 1) as f32,
            ),
        );
        geoms.push(show_cell(ui, cell_rect, *cell, state, view, events));
    }

    handle_drag(ui, &geoms, state, view, events);
}

fn handle_drag(
    ui: &mut Ui,
    geoms: &[CellGeometry],
    state: &mut UiState,
    view: &View,
    events: &mut Vec<UiEvent>,
) {
    let Some(drag) = state.drag.clone() else {
        return;
    };
    let Some(task) = view.store.find(drag.task_id) else {
        state.drag = None;
        return;
    };
    let colors = view.colors;
    let pointer = ui.ctx().pointer_latest_pos();

    let mut target: Option<(CellGeometry, usize, f32)> = None;
    if let Some(pos) = pointer
        && let Some(geo) = geoms.iter().find(|g| g.rect.contains(pos))
    {
        let (group_index, line_content) =
            drop_position(geo, pos, view.store, drag.task_id, task.completed);
        let raw = group_insert_index_to_raw(
            view.store,
            geo.cell.to_option(),
            Some(drag.task_id),
            task.completed,
            group_index,
        );
        target = Some((geo.clone(), raw as usize, line_content));
    }

    if let Some((geo, _raw, line_content)) = &target {
        let screen_y = (geo.viewport_rect.top() - geo.offset + *line_content)
            .clamp(geo.viewport_rect.top(), geo.viewport_rect.bottom());
        let char_w = crate::ui::text_width(ui, "-");
        let dash_count = ((geo.viewport_rect.width() / char_w).ceil() as usize).max(1);
        let dashes = "-".repeat(dash_count);
        let painter = ui.painter().with_clip_rect(geo.viewport_rect);
        let galley = painter.layout_no_wrap(dashes, font(), colors.selected);
        let y_top = (screen_y - galley.size().y / 2.0).clamp(
            geo.viewport_rect.top(),
            (geo.viewport_rect.bottom() - galley.size().y).max(geo.viewport_rect.top()),
        );
        painter.galley(
            egui::pos2(geo.viewport_rect.left(), y_top),
            galley,
            colors.selected,
        );

        if let Some(pos) = pointer {
            let edge = 20.0;
            let mut delta = 0.0_f32;
            if pos.y < geo.viewport_rect.top() + edge {
                delta = -16.0;
            } else if pos.y > geo.viewport_rect.bottom() - edge {
                delta = 16.0;
            }
            if delta != 0.0 {
                let max_offset = (geo.content_height - geo.viewport_rect.height()).max(0.0);
                let new_offset = (geo.offset + delta).clamp(0.0, max_offset);
                state.scroll.insert(geo.cell, new_offset);
            }
        }
    }
    ui.ctx().request_repaint();

    let released =
        ui.input(|i| i.pointer.any_released()) || !ui.input(|i| i.pointer.primary_down());
    if released {
        if let Some((geo, raw, _)) = target {
            let old_raw = view.store.raw_index_of(drag.task_id).unwrap_or(usize::MAX);
            let same = geo.cell.to_option() == task.assigned_date && raw == old_raw;
            if !same {
                events.push(UiEvent::MoveTaskRaw {
                    id: drag.task_id,
                    to: geo.cell.to_option(),
                    position: raw as u32,
                });
            }
        }
        state.drag = None;
    }
}

fn drop_position(
    geo: &CellGeometry,
    pointer: egui::Pos2,
    store: &Store,
    drag_id: uuid::Uuid,
    completed: bool,
) -> (usize, f32) {
    let content_y = geo.offset + (pointer.y - geo.viewport_rect.top());
    let display = store.display_tasks_in_cell(geo.cell.to_option());
    let mut group: Vec<(f32, f32)> = Vec::new();
    for task in display {
        if task.id == drag_id || task.completed != completed {
            continue;
        }
        if let Some(tg) = geo.tasks.iter().find(|t| t.id == task.id) {
            group.push((tg.content_top, tg.content_bottom));
        }
    }
    let mut group_index = group.len();
    for (i, (top, bottom)) in group.iter().enumerate() {
        let mid = (top + bottom) / 2.0;
        if content_y < mid {
            group_index = i;
            break;
        }
    }
    let line_content = if !group.is_empty() {
        if group_index < group.len() {
            group[group_index].0
        } else {
            group.last().map(|(_, b)| *b).unwrap_or(0.0)
        }
    } else if completed {
        let mut y: f32 = 0.0;
        for task in store.display_tasks_in_cell(geo.cell.to_option()) {
            if task.id == drag_id || task.completed {
                continue;
            }
            if let Some(tg) = geo.tasks.iter().find(|t| t.id == task.id) {
                y = y.max(tg.content_bottom);
            }
        }
        y
    } else {
        0.0
    };
    (group_index, line_content)
}
