use std::sync::Arc;

use eframe::egui::{
    self, Align, Frame, Id, Key, Layout, Margin, Modifiers, Popup, PopupCloseBehavior, Rect, Sense,
    Stroke, TextEdit, UiBuilder,
};
use uuid::Uuid;

use crate::dates;
use crate::model::{normalize_note, normalize_title, sanitize_title_input};
use crate::ui::{
    CellId, DragState, Editor, EditorKind, Selection, UiEvent, UiState, View, add_field_id,
    commit_active_editor, deactivate_editor, editor_id, font, line_height, paint_text, text_width,
};

#[derive(Clone, Debug)]
pub struct TaskGeometry {
    pub id: Uuid,
    pub content_top: f32,
    pub content_bottom: f32,
}

#[derive(Clone, Debug)]
pub struct CellGeometry {
    pub cell: CellId,
    pub rect: Rect,
    pub viewport_rect: Rect,
    pub content_height: f32,
    pub offset: f32,
    pub tasks: Vec<TaskGeometry>,
}

struct Item {
    id: Uuid,
    title_galley: Option<Arc<egui::Galley>>,
    height: f32,
    content_top: f32,
    content_bottom: f32,
}

struct ScrollLayout {
    offset: f32,
    top_indicator: f32,
    bottom_indicator: f32,
    hidden_above: usize,
    hidden_below: usize,
    viewport_h: f32,
}

fn compute_scroll_layout(
    avail_h: f32,
    total_h: f32,
    items: &[Item],
    initial_offset: f32,
    lh: f32,
) -> ScrollLayout {
    let mut top = 0.0_f32;
    let mut bottom = 0.0_f32;
    let mut offset = initial_offset;
    let mut viewport_h = avail_h.max(0.0);
    let mut hidden_above = 0usize;
    let mut hidden_below = 0usize;
    for _ in 0..8 {
        viewport_h = (avail_h - top - bottom).max(0.0);
        let max_offset = (total_h - viewport_h).max(0.0);
        offset = offset.clamp(0.0, max_offset);
        hidden_above = items
            .iter()
            .filter(|item| item.content_bottom <= offset + 0.01)
            .count();
        hidden_below = if viewport_h <= 0.0 {
            if total_h > 0.0 { items.len() } else { 0 }
        } else {
            items
                .iter()
                .filter(|item| item.content_top >= offset + viewport_h - 0.01)
                .count()
        };
        let new_top = if hidden_above > 0 { lh } else { 0.0 };
        let new_bottom = if hidden_below > 0 { lh } else { 0.0 };
        if (new_top - top).abs() < 0.01 && (new_bottom - bottom).abs() < 0.01 {
            top = new_top;
            bottom = new_bottom;
            break;
        }
        top = new_top;
        bottom = new_bottom;
    }
    ScrollLayout {
        offset,
        top_indicator: top,
        bottom_indicator: bottom,
        hidden_above,
        hidden_below,
        viewport_h,
    }
}

pub fn show_cell(
    ui: &mut egui::Ui,
    rect: Rect,
    cell: CellId,
    state: &mut UiState,
    view: &View,
    events: &mut Vec<UiEvent>,
) -> CellGeometry {
    let colors = view.colors;
    let lh = line_height(ui);
    let char_w = text_width(ui, "0");
    let inner = rect.shrink(8.0);

    let header_rect = Rect::from_min_max(
        egui::pos2(inner.left(), inner.top()),
        egui::pos2(inner.right(), inner.top() + lh),
    );
    let add_rect = Rect::from_min_max(
        egui::pos2(inner.left(), inner.bottom() - lh),
        egui::pos2(inner.right(), inner.bottom()),
    );
    let list_top = header_rect.bottom() + 4.0;
    let list_bottom = (add_rect.top() - 4.0).max(list_top);
    let list_rect = Rect::from_min_max(
        egui::pos2(inner.left(), list_top),
        egui::pos2(inner.right(), list_bottom),
    );
    let row_width = inner.width().max(1.0);
    let editor_prompt_w = text_width(ui, "> ");

    let header_label = match cell {
        CellId::Date(d) => dates::format_day_short(d),
        CellId::Inbox => "Inbox".to_owned(),
    };
    let header_selected = matches!(state.selection, Some(Selection::Cell(c)) if c == cell);
    let header_color = if header_selected {
        colors.selected
    } else if matches!(cell, CellId::Date(d) if d == view.today) {
        colors.today
    } else {
        colors.text
    };
    let header_resp = ui.interact(
        header_rect,
        Id::unique(("cell_header", cell)),
        Sense::click(),
    );
    paint_text(
        ui.painter(),
        header_rect.left_top(),
        &header_label,
        header_color,
    );
    if header_resp.clicked() {
        deactivate_editor(ui.ctx(), state, view.store, events);
        state.selection = Some(Selection::Cell(cell));
    }

    if let Some(editor) = state.editor.as_ref() {
        let task_exists = view.store.find(editor.task_id).is_some();
        let exists_here = view
            .store
            .find(editor.task_id)
            .map(|t| t.assigned_date == cell.to_option())
            .unwrap_or(false);
        let editor_id_value = editor.task_id;
        let is_note = matches!(editor.kind, EditorKind::Note);
        if !task_exists {
            state.editor = None;
        } else if exists_here
            && is_note
            && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter))
        {
            commit_active_editor(state, view.store, events);
            ui.memory_mut(|m| m.surrender_focus(editor_id(editor_id_value)));
        }
    }

    let editor_here = state.editor.as_ref().and_then(|editor| {
        let task = view.store.find(editor.task_id)?;
        if task.assigned_date == cell.to_option() {
            Some((editor.task_id, editor.kind.clone()))
        } else {
            None
        }
    });

    let display = view.store.display_tasks_in_cell(cell.to_option());
    let checkbox_w = 4.0 * char_w;
    let note_width = (row_width - checkbox_w).max(char_w);
    let note_field_w = (note_width - editor_prompt_w).max(char_w);
    let title_wrap_w = (note_width - 3.0 * char_w).max(char_w);
    let mut items: Vec<Item> = Vec::with_capacity(display.len());
    let mut content_y = 0.0_f32;
    for (idx, task) in display.iter().enumerate() {
        let editing_title =
            matches!(editor_here.as_ref(), Some((id, EditorKind::Title)) if *id == task.id);
        let editing_note =
            matches!(editor_here.as_ref(), Some((id, EditorKind::Note)) if *id == task.id);

        let title_h;
        let title_galley;
        if editing_title {
            title_h = lh;
            title_galley = None;
        } else {
            let galley = ui
                .painter()
                .layout(task.title.clone(), font(), colors.text, title_wrap_w);
            title_h = galley.size().y.max(lh);
            title_galley = Some(galley);
        }
        let note_h = if editing_note {
            let buffer = state
                .editor
                .as_ref()
                .map(|e| e.buffer.clone())
                .unwrap_or_default();
            let galley = ui
                .painter()
                .layout(buffer, font(), colors.selected, note_field_w);
            galley.size().y.max(lh)
        } else {
            0.0
        };
        let height = title_h + note_h;
        let top = content_y;
        let bottom = top + height;
        items.push(Item {
            id: task.id,
            title_galley,
            height,
            content_top: top,
            content_bottom: bottom,
        });
        content_y = bottom + if idx + 1 < display.len() { 2.0 } else { 0.0 };
    }
    let total_h = content_y;

    let list_h = list_rect.height().max(0.0);
    let pointer = ui.ctx().pointer_hover_pos();
    let over_list = pointer.map(|p| list_rect.contains(p)).unwrap_or(false);
    let scroll_delta = ui.input(|i| i.smooth_scroll_delta.y);
    let mut offset = state.scroll.get(&cell).copied().unwrap_or(0.0);
    if over_list && scroll_delta != 0.0 && state.drag.is_none() && !Popup::is_any_open(ui.ctx()) {
        offset -= scroll_delta;
    }
    let mut layout = compute_scroll_layout(list_h, total_h, &items, offset, lh);
    let pending = state.pending_scroll_task;
    if let Some((pending_cell, pending_id)) = pending
        && pending_cell == cell
    {
        if let Some(item) = items.iter().find(|item| item.id == pending_id) {
            let vh = layout.viewport_h;
            if item.content_bottom > layout.offset + vh + 0.01 {
                layout.offset = item.content_bottom - vh;
            } else if item.content_top < layout.offset - 0.01 {
                layout.offset = item.content_top;
            }
        }
        state.pending_scroll_task = None;
        layout = compute_scroll_layout(list_h, total_h, &items, layout.offset, lh);
    }
    let offset = layout.offset;
    state.scroll.insert(cell, offset);

    let viewport_rect = Rect::from_min_max(
        egui::pos2(list_rect.left(), list_rect.top() + layout.top_indicator),
        egui::pos2(
            list_rect.right(),
            list_rect.bottom() - layout.bottom_indicator,
        ),
    );
    let viewport_rect = Rect::from_min_max(
        viewport_rect.min,
        egui::pos2(
            viewport_rect.max.x,
            viewport_rect.max.y.max(viewport_rect.min.y),
        ),
    );

    if layout.hidden_above > 0 {
        paint_text(
            ui.painter(),
            egui::pos2(list_rect.left(), list_rect.top()),
            &format!("↑ {} more", layout.hidden_above),
            colors.muted,
        );
    }
    if layout.hidden_below > 0 {
        paint_text(
            ui.painter(),
            egui::pos2(list_rect.left(), list_rect.bottom() - lh),
            &format!("↓ {} more", layout.hidden_below),
            colors.muted,
        );
    }

    let painter = ui.painter().with_clip_rect(viewport_rect);
    let content_top_y = viewport_rect.top() - offset;
    let pointer_pos = pointer;

    for (idx, task) in display.iter().enumerate() {
        let item = &items[idx];
        let row_top = content_top_y + item.content_top;
        let row_screen = Rect::from_min_max(
            egui::pos2(inner.left(), row_top),
            egui::pos2(inner.right(), row_top + item.height),
        );
        if row_screen.bottom() <= viewport_rect.top() || row_screen.top() >= viewport_rect.bottom()
        {
            continue;
        }
        let visible_rect = row_screen.intersect(viewport_rect);
        if visible_rect.width() <= 0.0 || visible_rect.height() <= 0.0 {
            continue;
        }

        let selected = matches!(state.selection, Some(Selection::Task(id)) if id == task.id)
            || state
                .drag
                .as_ref()
                .map(|d| d.task_id == task.id)
                .unwrap_or(false);
        let base_color = if selected {
            colors.selected
        } else if task.completed {
            colors.muted
        } else {
            colors.text
        };

        let editing_title =
            matches!(editor_here.as_ref(), Some((id, EditorKind::Title)) if *id == task.id);
        let editing_note =
            matches!(editor_here.as_ref(), Some((id, EditorKind::Note)) if *id == task.id);

        let checkbox_text = if task.completed { "[x]" } else { "[ ]" };
        painter.galley_with_override_text_color(
            egui::pos2(inner.left(), row_top),
            ui.painter()
                .layout_no_wrap(checkbox_text.to_owned(), font(), base_color),
            base_color,
        );
        let checkbox_rect = Rect::from_min_size(
            egui::pos2(inner.left(), row_top),
            egui::vec2(checkbox_w, lh),
        )
        .intersect(visible_rect);

        if editing_title {
            let mut lost = false;
            let editor_rect = Rect::from_min_max(
                egui::pos2(inner.left() + checkbox_w, row_top),
                egui::pos2(inner.right(), row_top + lh),
            );
            paint_text(&painter, editor_rect.left_top(), ">", colors.selected);
            let field_rect = Rect::from_min_max(
                egui::pos2(editor_rect.left() + editor_prompt_w, editor_rect.top()),
                editor_rect.max,
            );
            if let Some(ed) = state.editor.as_mut()
                && ed.task_id == task.id
            {
                let resp = ui
                    .scope_builder(
                        UiBuilder::new()
                            .max_rect(field_rect)
                            .layout(Layout::left_to_right(Align::Center)),
                        |ui| {
                            ui.set_clip_rect(viewport_rect);
                            let out = TextEdit::singleline(&mut ed.buffer)
                                .id(editor_id(task.id))
                                .font(font())
                                .text_color(colors.selected)
                                .frame(Frame::NONE)
                                .margin(Margin::ZERO)
                                .desired_width(field_rect.width())
                                .show(ui);
                            out.response
                        },
                    )
                    .inner;
                ed.buffer = sanitize_title_input(&ed.buffer);
                lost = resp.lost_focus();
            }
            if lost {
                let normalized = state
                    .editor
                    .as_ref()
                    .map(|e| normalize_title(&e.buffer))
                    .unwrap_or_default();
                if !normalized.is_empty() && normalized != task.title {
                    events.push(UiEvent::CommitTitle {
                        id: task.id,
                        title: normalized,
                    });
                }
                state.editor = None;
                ui.memory_mut(|m| m.surrender_focus(editor_id(task.id)));
            }
            continue;
        }

        let title_pos = egui::pos2(inner.left() + checkbox_w, row_top);
        if let Some(galley) = &item.title_galley {
            painter.galley_with_override_text_color(title_pos, galley.clone(), base_color);
        }

        if editing_note {
            let note_rect = Rect::from_min_max(
                egui::pos2(inner.left() + checkbox_w, row_top + lh),
                egui::pos2(inner.right(), row_top + item.height.max(lh)),
            );
            paint_text(&painter, note_rect.left_top(), ">", colors.selected);
            let field_rect = Rect::from_min_max(
                egui::pos2(note_rect.left() + editor_prompt_w, note_rect.top()),
                note_rect.max,
            );
            let mut lost = false;
            if let Some(ed) = state.editor.as_mut()
                && ed.task_id == task.id
            {
                let resp = ui
                    .scope_builder(
                        UiBuilder::new()
                            .max_rect(field_rect)
                            .layout(Layout::top_down(Align::Min)),
                        |ui| {
                            ui.set_clip_rect(viewport_rect);
                            let out = TextEdit::multiline(&mut ed.buffer)
                                .id(editor_id(task.id))
                                .font(font())
                                .text_color(colors.selected)
                                .frame(Frame::NONE)
                                .margin(Margin::ZERO)
                                .desired_width(field_rect.width())
                                .desired_rows(1)
                                .show(ui);
                            out.response
                        },
                    )
                    .inner;
                ed.buffer = normalize_note(&ed.buffer);
                lost = resp.lost_focus();
            }
            if lost {
                let normalized = state
                    .editor
                    .as_ref()
                    .map(|e| normalize_note(&e.buffer))
                    .unwrap_or_default();
                if normalized != task.note {
                    events.push(UiEvent::CommitNote {
                        id: task.id,
                        note: normalized,
                    });
                }
                state.editor = None;
                ui.memory_mut(|m| m.surrender_focus(editor_id(task.id)));
            }
            continue;
        }

        let mut star_rect = Rect::NOTHING;
        let has_note = !task.note.is_empty();
        if has_note
            && let Some(galley) = &item.title_galley
            && let Some(last) = galley.rows.last()
        {
            let last_rect = last.rect();
            let star_pos = egui::pos2(
                title_pos.x + last_rect.right() + 2.0,
                title_pos.y + last_rect.top(),
            );
            star_rect =
                Rect::from_min_size(star_pos, egui::vec2(char_w, lh)).intersect(visible_rect);
            if star_rect.width() > 0.0 {
                let resp = ui.interact(
                    star_rect,
                    Id::unique(("task_star", task.id)),
                    Sense::click(),
                );
                let star_hovered = resp.hovered();
                let star_color = if selected || star_hovered {
                    colors.selected
                } else {
                    colors.muted
                };
                painter.galley_with_override_text_color(
                    star_pos,
                    ui.painter()
                        .layout_no_wrap("*".to_owned(), font(), star_color),
                    star_color,
                );
                if resp.clicked() {
                    deactivate_editor(ui.ctx(), state, view.store, events);
                    state.selection = Some(Selection::Task(task.id));
                    state.editor = Some(Editor {
                        task_id: task.id,
                        kind: EditorKind::Note,
                        buffer: task.note.clone(),
                    });
                    state.pending_focus = Some(editor_id(task.id));
                    state.pending_editor_scroll = true;
                    continue;
                }
            }
        }

        if checkbox_rect.width() > 0.0 {
            let checkbox_resp = ui.interact(
                checkbox_rect,
                Id::unique(("task_check", task.id)),
                Sense::click(),
            );
            if checkbox_resp.clicked() {
                deactivate_editor(ui.ctx(), state, view.store, events);
                events.push(UiEvent::ToggleCompleted(task.id));
                continue;
            }
        }

        let row_resp = ui.interact(
            visible_rect,
            Id::unique(("task_row", task.id)),
            Sense::click_and_drag(),
        );
        let over_star = pointer_pos.map(|p| star_rect.contains(p)).unwrap_or(false);
        let over_check = pointer_pos
            .map(|p| checkbox_rect.contains(p))
            .unwrap_or(false);

        let delete_rect = Rect::from_min_size(
            egui::pos2(inner.right() - char_w, row_top),
            egui::vec2(char_w, lh),
        );
        let over_delete = pointer_pos
            .map(|p| delete_rect.contains(p) && visible_rect.contains(p))
            .unwrap_or(false);
        let mut delete_clicked = false;
        if row_resp.hovered() || over_delete {
            let delete_resp = ui.interact(
                delete_rect.intersect(visible_rect),
                Id::unique(("task_delete", task.id)),
                Sense::click(),
            );
            let del_color = if delete_resp.hovered() {
                colors.danger
            } else {
                colors.muted
            };
            painter.galley_with_override_text_color(
                delete_rect.left_top(),
                ui.painter()
                    .layout_no_wrap("×".to_owned(), font(), del_color),
                del_color,
            );
            if delete_resp.clicked() {
                delete_clicked = true;
                deactivate_editor(ui.ctx(), state, view.store, events);
                events.push(UiEvent::Delete(task.id));
            }
        }
        if delete_clicked {
            continue;
        }

        if row_resp.drag_started() && !over_delete && !over_star && !over_check {
            deactivate_editor(ui.ctx(), state, view.store, events);
            state.selection = Some(Selection::Task(task.id));
            state.drag = Some(DragState { task_id: task.id });
            continue;
        }
        if row_resp.clicked() && !over_delete && !over_star && !over_check {
            deactivate_editor(ui.ctx(), state, view.store, events);
            state.selection = Some(Selection::Task(task.id));
            state.editor = Some(Editor {
                task_id: task.id,
                kind: EditorKind::Title,
                buffer: task.title.clone(),
            });
            state.pending_focus = Some(editor_id(task.id));
            state.pending_editor_scroll = true;
            continue;
        }
        if row_resp.secondary_clicked() && !over_delete && !over_star && !over_check {
            deactivate_editor(ui.ctx(), state, view.store, events);
            state.selection = Some(Selection::Task(task.id));
        }

        let menu_frame = Frame::NONE
            .fill(colors.background)
            .stroke(Stroke::new(1.0, colors.line))
            .inner_margin(Margin::same(6))
            .corner_radius(0)
            .shadow(egui::Shadow::NONE);
        let _ = Popup::context_menu(&row_resp)
            .close_behavior(PopupCloseBehavior::CloseOnClick)
            .frame(menu_frame)
            .show(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                let item =
                    crate::ui::flat_button(ui, "Move to date…", colors.text, colors.selected);
                if item.clicked() {
                    events.push(UiEvent::OpenMoveToDate(task.id));
                    Popup::close_all(ui.ctx());
                }
            });
    }

    let add_id = add_field_id(cell);
    let add_focused = ui.memory(|m| m.has_focus(add_id));
    let prompt = "> ";
    let prompt_w = text_width(ui, prompt);
    let prompt_color = if add_focused {
        colors.selected
    } else {
        colors.muted
    };
    paint_text(ui.painter(), add_rect.left_top(), ">", prompt_color);
    let prompt_rect = Rect::from_min_size(add_rect.left_top(), egui::vec2(prompt_w, lh));
    let prompt_resp = ui.interact(
        prompt_rect,
        Id::unique(("add_prompt", cell)),
        Sense::click(),
    );
    if prompt_resp.clicked() {
        ui.memory_mut(|m| m.request_focus(add_id));
    }
    let field_rect = Rect::from_min_max(
        egui::pos2(add_rect.left() + prompt_w, add_rect.top()),
        egui::pos2(add_rect.right(), add_rect.bottom()),
    );
    let buffer = state.add_buffers.entry(cell).or_default();
    let resp = ui
        .scope_builder(
            UiBuilder::new()
                .max_rect(field_rect)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                let out = TextEdit::singleline(buffer)
                    .id(add_id)
                    .font(font())
                    .text_color(if add_focused {
                        colors.selected
                    } else {
                        colors.text
                    })
                    .frame(Frame::NONE)
                    .margin(Margin::ZERO)
                    .desired_width(field_rect.width())
                    .show(ui);
                out.response
            },
        )
        .inner;
    *buffer = sanitize_title_input(buffer);
    let enter = ui.input(|i| i.key_pressed(Key::Enter));
    if resp.lost_focus() && enter {
        let normalized = normalize_title(buffer);
        if !normalized.is_empty() {
            events.push(UiEvent::AddCell {
                cell,
                title: normalized,
            });
        }
        buffer.clear();
        ui.memory_mut(|m| m.request_focus(add_id));
    }

    CellGeometry {
        cell,
        rect,
        viewport_rect,
        content_height: total_h,
        offset,
        tasks: items
            .iter()
            .map(|item| TaskGeometry {
                id: item.id,
                content_top: item.content_top,
                content_bottom: item.content_bottom,
            })
            .collect(),
    }
}
