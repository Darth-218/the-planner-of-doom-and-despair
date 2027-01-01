pub mod banner;
pub mod calendar;
pub mod cell;
pub mod grid;
pub mod header;
pub mod input_bar;
pub mod settings;
pub mod theme;
pub mod theme_editor;

use std::collections::HashMap;
use std::hash::Hash;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use eframe::egui::{
    self, Color32, Context, FontFamily, FontId, Id, Key, Modifiers, Popup, Rect, Response, Sense,
    Ui,
};
use uuid::Uuid;

use crate::dates;
use crate::model::Store;
use crate::settings::Settings;
use crate::ui::theme::ThemeColors;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CellId {
    Date(NaiveDate),
    Inbox,
}

impl CellId {
    pub fn from_option(date: Option<NaiveDate>) -> Self {
        match date {
            Some(d) => Self::Date(d),
            None => Self::Inbox,
        }
    }

    pub fn to_option(self) -> Option<NaiveDate> {
        match self {
            Self::Date(d) => Some(d),
            Self::Inbox => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    Cell(CellId),
    Task(Uuid),
}

#[derive(Clone, Debug)]
pub enum EditorKind {
    Title,
    Note,
}

#[derive(Clone, Debug)]
pub struct Editor {
    pub task_id: Uuid,
    pub kind: EditorKind,
    pub buffer: String,
}

#[derive(Clone, Debug)]
pub struct DragState {
    pub task_id: Uuid,
}

#[derive(Clone, Debug)]
pub struct CalendarState {
    pub year: i32,
    pub month: u32,
    pub focus_day: NaiveDate,
    pub move_task: Option<Uuid>,
}

#[derive(Default)]
pub struct UiState {
    pub selection: Option<Selection>,
    pub scroll: HashMap<CellId, f32>,
    pub add_buffers: HashMap<CellId, String>,
    pub input_buffer: String,
    pub editor: Option<Editor>,
    pub drag: Option<DragState>,
    pub calendar: Option<CalendarState>,
    pub pending_focus: Option<Id>,
    pub pending_scroll_task: Option<(CellId, Uuid)>,
    pub pending_editor_scroll: bool,
    pub settings_open: bool,
    pub theme_editor: Option<theme_editor::ThemeEditorState>,
    pub calendar_anchor: Option<Rect>,
}

#[derive(Clone, Debug)]
pub enum PausedView {
    Unreadable,
    NewerVersion(u32),
}

#[derive(Clone, Debug)]
pub struct BannersView {
    pub failed_save: Option<String>,
    pub paused: Option<PausedView>,
    pub paused_dismissed: bool,
    pub theme_error: Option<String>,
    pub error_message: Option<String>,
    pub replay_notice: Option<String>,
    pub input_notice: Option<String>,
    pub rollover_count: usize,
}

#[derive(Clone, Debug)]
pub enum StartupView {
    Corrupt,
    NewerVersion(u32),
    MissingFolder(PathBuf),
}

#[derive(Clone, Debug)]
pub struct FolderPromptView {
    pub path: PathBuf,
}

pub struct View<'a> {
    pub store: &'a Store,
    pub settings: &'a Settings,
    pub colors: ThemeColors,
    pub today: NaiveDate,
    pub viewed_focus: NaiveDate,
    pub themes_dir: &'a Path,
    pub data_folder: &'a Path,
    pub banners: BannersView,
    pub startup: Option<StartupView>,
    pub folder_prompt: Option<FolderPromptView>,
}

impl<'a> View<'a> {
    pub fn viewed_dates(&self) -> [NaiveDate; 7] {
        dates::week_dates(self.viewed_focus, self.settings.week_start)
    }

    pub fn default_add_cell(&self) -> CellId {
        match self.settings.input_target {
            crate::settings::InputTarget::Inbox => CellId::Inbox,
            crate::settings::InputTarget::Today => CellId::Date(self.today),
        }
    }

    pub fn data_folder_display(&self) -> String {
        self.data_folder.display().to_string()
    }

    pub fn other_add_cell(&self) -> CellId {
        match self.settings.input_target {
            crate::settings::InputTarget::Inbox => CellId::Date(self.today),
            crate::settings::InputTarget::Today => CellId::Inbox,
        }
    }
}

#[derive(Debug)]
pub enum UiEvent {
    ShowWeek(NaiveDate),
    Today,
    ShiftWeek(i64),
    AddQuick {
        title: String,
        cell: CellId,
    },
    AddCell {
        cell: CellId,
        title: String,
    },
    CommitTitle {
        id: Uuid,
        title: String,
    },
    CommitNote {
        id: Uuid,
        note: String,
    },
    Delete(Uuid),
    ToggleCompleted(Uuid),
    MoveToCell {
        id: Uuid,
        cell: CellId,
    },
    MoveTaskRaw {
        id: Uuid,
        to: Option<NaiveDate>,
        position: u32,
    },
    Reorder {
        id: Uuid,
        delta: i32,
    },
    MoveToDate {
        id: Uuid,
        date: Option<NaiveDate>,
    },
    Undo,
    Redo,
    MoveRollover(crate::settings::InputTarget),
    DismissRollover,
    DismissPaused,
    OverwriteBadFile,
    DismissError,
    DismissThemeError,
    DismissReplayNotice,
    DismissInputNotice,
    RetryStartup,
    StartFresh,
    ChooseFolder,
    UseExistingFolderFile,
    CancelFolderPrompt,
    SetWeekStart(chrono::Weekday),
    SetInputTarget(crate::settings::InputTarget),
    SetTheme(crate::settings::ThemeChoice),
    SetBackupInterval(crate::settings::BackupInterval),
    SetBackupsKeep(usize),
    SetGridMarginHorizontal(u32),
    SetGridMarginVertical(u32),
    PickDataFolder,
    OpenCalendar,
    OpenMoveToDate(Uuid),
}

pub fn font() -> FontId {
    FontId::new(14.0, FontFamily::Monospace)
}

pub fn line_height(ui: &Ui) -> f32 {
    ui.painter()
        .layout_no_wrap("Ag".to_owned(), font(), Color32::WHITE)
        .size()
        .y
}

pub fn text_width(ui: &Ui, text: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font(), Color32::WHITE)
        .size()
        .x
}

pub fn paint_text(painter: &egui::Painter, pos: egui::Pos2, text: &str, color: Color32) -> Rect {
    let galley = painter.layout_no_wrap(text.to_owned(), font(), color);
    let rect = Rect::from_min_size(pos, galley.size());
    painter.galley(pos, galley, color);
    rect
}

pub fn label_button(
    ui: &mut Ui,
    pos: egui::Pos2,
    id_salt: impl Hash + std::fmt::Debug,
    label: &str,
    base: Color32,
    hover: Color32,
) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font(), base);
    let rect = Rect::from_min_size(pos, galley.size());
    let resp = ui.interact(rect, Id::unique(("label_button", id_salt)), Sense::click());
    let color = if resp.hovered() { hover } else { base };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font(), color);
    ui.painter().galley(pos, galley, color);
    resp
}

pub fn flat_button(ui: &mut Ui, label: &str, color: Color32, hover: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font(), color);
    let size = galley.size();
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let c = if resp.hovered() { hover } else { color };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font(), c);
    ui.painter().galley(rect.min, galley, c);
    resp
}

pub fn input_bar_id() -> Id {
    Id::unique("planner_input_bar")
}

pub fn add_field_id(cell: CellId) -> Id {
    Id::unique(("planner_add", cell))
}

pub fn editor_id(task_id: Uuid) -> Id {
    Id::unique(("planner_editor", task_id))
}

pub fn settings_modal_id() -> Id {
    Id::unique("planner_settings_modal")
}

pub fn theme_editor_modal_id() -> Id {
    Id::unique("planner_theme_editor_modal")
}

pub fn calendar_popup_id() -> Id {
    Id::unique("planner_calendar_popup")
}

pub fn handle_keys(ctx: &Context, state: &mut UiState, view: &View, events: &mut Vec<UiEvent>) {
    if state.settings_open || state.theme_editor.is_some() {
        return;
    }
    if let Some(id) = state.pending_focus.take() {
        ctx.memory_mut(|m| m.request_focus(id));
    }

    let esc = ctx.input(|i| i.key_pressed(Key::Escape));
    if esc {
        if Popup::is_any_open(ctx) {
            Popup::close_all(ctx);
            return;
        }
        if state.drag.is_some() {
            state.drag = None;
            return;
        }
        let focused = ctx.memory(|m| m.focused());
        if focused == Some(input_bar_id()) {
            if !state.input_buffer.is_empty() {
                state.input_buffer.clear();
            } else {
                ctx.memory_mut(|m| m.surrender_focus(input_bar_id()));
                if matches!(state.selection, Some(Selection::Cell(_))) {
                    state.selection = None;
                }
            }
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            return;
        }
        if let Some(editor) = state.editor.clone()
            && (focused == Some(editor_id(editor.task_id)) || focused.is_none())
        {
            state.editor = None;
            ctx.memory_mut(|m| m.surrender_focus(editor_id(editor.task_id)));
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            return;
        }
        let dates = view.viewed_dates();
        let mut add_cells: Vec<CellId> = dates.iter().map(|d| CellId::Date(*d)).collect();
        add_cells.push(CellId::Inbox);
        for cell in add_cells {
            let id = add_field_id(cell);
            if focused == Some(id) {
                if let Some(buf) = state.add_buffers.get_mut(&cell) {
                    if !buf.is_empty() {
                        buf.clear();
                    } else {
                        ctx.memory_mut(|m| m.surrender_focus(id));
                        if state.selection == Some(Selection::Cell(cell)) {
                            state.selection = None;
                        }
                    }
                } else {
                    ctx.memory_mut(|m| m.surrender_focus(id));
                    if state.selection == Some(Selection::Cell(cell)) {
                        state.selection = None;
                    }
                }
                ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                return;
            }
        }
        if state.selection.is_some() {
            state.selection = None;
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            return;
        }
    }

    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::N)) {
        commit_active_editor(state, view.store, events);
        state.pending_focus = Some(input_bar_id());
        return;
    }

    if state.calendar.is_some() && Popup::is_id_open(ctx, calendar_popup_id()) {
        return;
    }

    let focused = ctx.memory(|m| m.focused());
    if focused.is_some() || Popup::is_any_open(ctx) || state.drag.is_some() {
        return;
    }

    let dates = view.viewed_dates();
    let viewed_cells: [CellId; 8] = [
        CellId::Date(dates[0]),
        CellId::Date(dates[1]),
        CellId::Date(dates[2]),
        CellId::Date(dates[3]),
        CellId::Date(dates[4]),
        CellId::Date(dates[5]),
        CellId::Date(dates[6]),
        CellId::Inbox,
    ];

    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)) {
        commit_active_editor(state, view.store, events);
        events.push(UiEvent::Redo);
        return;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
        commit_active_editor(state, view.store, events);
        events.push(UiEvent::Undo);
        return;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) {
        state.selection = None;
        events.push(UiEvent::ShiftWeek(-1));
        return;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) {
        state.selection = None;
        events.push(UiEvent::ShiftWeek(1));
        return;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::T)) {
        state.selection = None;
        events.push(UiEvent::Today);
        return;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Tab)) {
        let idx = cell_index(state.selection, &viewed_cells, view.store);
        let prev = (idx + 7) % 8;
        state.selection = Some(Selection::Cell(viewed_cells[prev]));
        return;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
        let idx = cell_index(state.selection, &viewed_cells, view.store);
        let next = (idx + 1) % 8;
        state.selection = Some(Selection::Cell(viewed_cells[next]));
        return;
    }

    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::A)) {
        if let Some(cell) = match state.selection {
            Some(Selection::Cell(c)) => Some(c),
            Some(Selection::Task(id)) => view
                .store
                .tasks
                .iter()
                .find(|t| t.id == id)
                .map(|t| CellId::from_option(t.assigned_date)),
            None => None,
        } {
            let id = add_field_id(cell);
            ctx.memory_mut(|m| m.request_focus(id));
        }
        return;
    }

    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::M)) {
        if let Some(Selection::Task(id)) = state.selection {
            events.push(UiEvent::OpenMoveToDate(id));
        }
        return;
    }

    match state.selection {
        Some(Selection::Cell(cell)) => {
            let display = view.store.display_tasks_in_cell(cell.to_option());
            if !display.is_empty() {
                if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
                    state.selection = Some(Selection::Task(display[0].id));
                } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
                    state.selection = Some(Selection::Task(display[display.len() - 1].id));
                }
            }
        }
        Some(Selection::Task(id)) => {
            let Some(task) = view.store.tasks.iter().find(|t| t.id == id) else {
                state.selection = None;
                return;
            };
            let date = task.assigned_date;
            let display = view.store.display_tasks_in_cell(date);
            let pos = display.iter().position(|t| t.id == id);
            if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowUp)) {
                events.push(UiEvent::Reorder { id, delta: -1 });
                return;
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowDown)) {
                events.push(UiEvent::Reorder { id, delta: 1 });
                return;
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
                if let Some(p) = pos
                    && p + 1 < display.len()
                {
                    state.selection = Some(Selection::Task(display[p + 1].id));
                }
                return;
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
                if let Some(p) = pos
                    && p > 0
                {
                    state.selection = Some(Selection::Task(display[p - 1].id));
                }
                return;
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
                state.editor = Some(Editor {
                    task_id: id,
                    kind: EditorKind::Title,
                    buffer: task.title.clone(),
                });
                state.pending_focus = Some(editor_id(id));
                state.pending_editor_scroll = true;
                return;
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::N)) {
                state.editor = Some(Editor {
                    task_id: id,
                    kind: EditorKind::Note,
                    buffer: task.note.clone(),
                });
                state.pending_focus = Some(editor_id(id));
                state.pending_editor_scroll = true;
                return;
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Space)) {
                events.push(UiEvent::ToggleCompleted(id));
                return;
            }
            if ctx.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::Delete)
                    || i.consume_key(Modifiers::NONE, Key::Backspace)
            }) {
                if let Some(p) = pos {
                    if p + 1 < display.len() {
                        state.selection = Some(Selection::Task(display[p + 1].id));
                    } else if p > 0 {
                        state.selection = Some(Selection::Task(display[p - 1].id));
                    } else {
                        state.selection = None;
                    }
                } else {
                    state.selection = None;
                }
                events.push(UiEvent::Delete(id));
                return;
            }
            let number_keys = [
                Key::Num0,
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
            ];
            for (idx, key) in number_keys.iter().enumerate() {
                if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, *key)) {
                    let cell = if idx == 0 {
                        CellId::Inbox
                    } else {
                        CellId::Date(dates[idx - 1])
                    };
                    events.push(UiEvent::MoveToCell { id, cell });
                    return;
                }
            }
        }
        None => {}
    }

    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::G)) {
        events.push(UiEvent::OpenCalendar);
    }
}

fn cell_index(selection: Option<Selection>, cells: &[CellId; 8], store: &Store) -> usize {
    match selection {
        Some(Selection::Cell(c)) => cells.iter().position(|x| *x == c).unwrap_or(0),
        Some(Selection::Task(id)) => store
            .find(id)
            .map(|task| CellId::from_option(task.assigned_date))
            .and_then(|cell| cells.iter().position(|x| *x == cell))
            .unwrap_or(0),
        None => 0,
    }
}

pub fn deactivate_editor(
    ctx: &Context,
    state: &mut UiState,
    store: &Store,
    events: &mut Vec<UiEvent>,
) {
    if let Some(editor) = state.editor.clone() {
        commit_active_editor(state, store, events);
        ctx.memory_mut(|m| m.surrender_focus(editor_id(editor.task_id)));
    }
}

pub fn commit_active_editor(state: &mut UiState, store: &Store, events: &mut Vec<UiEvent>) {
    let Some(editor) = state.editor.clone() else {
        return;
    };
    let Some(task) = store.tasks.iter().find(|t| t.id == editor.task_id) else {
        state.editor = None;
        return;
    };
    match editor.kind {
        EditorKind::Title => {
            let normalized = crate::model::normalize_title(&editor.buffer);
            if normalized != task.title {
                events.push(UiEvent::CommitTitle {
                    id: task.id,
                    title: normalized,
                });
            }
        }
        EditorKind::Note => {
            let normalized = crate::model::normalize_note(&editor.buffer);
            if normalized != task.note {
                events.push(UiEvent::CommitNote {
                    id: task.id,
                    note: normalized,
                });
            }
        }
    }
    state.editor = None;
}

pub fn run_ui(ui: &mut Ui, state: &mut UiState, view: &View, events: &mut Vec<UiEvent>) {
    if view.startup.is_some() || view.folder_prompt.is_some() {
        Popup::close_all(ui.ctx());
        show_modal(ui, view, state, events);
        return;
    }
    handle_keys(ui.ctx(), state, view, events);
    let content = ui.max_rect().shrink(12.0);
    let lh = line_height(ui);
    let mut y = content.top();
    let header_rect = Rect::from_min_max(
        egui::pos2(content.left(), y),
        egui::pos2(content.right(), y + lh),
    );
    header::show_header(ui, header_rect, state, view, events);
    y += lh + 8.0;
    let input_rect = Rect::from_min_max(
        egui::pos2(content.left(), y),
        egui::pos2(content.right(), y + lh),
    );
    input_bar::show_input_bar(ui, input_rect, state, view, events);
    y += lh + 8.0;
    let banner_area = Rect::from_min_max(
        egui::pos2(content.left(), y),
        egui::pos2(content.right(), content.bottom()),
    );
    let banner_h = banner::show_banners(ui, banner_area, state, view, events);
    y += banner_h;
    let grid_area = Rect::from_min_max(
        egui::pos2(content.left(), y),
        egui::pos2(content.right(), content.bottom()),
    );
    let margin_h = view.settings.grid_margin_horizontal as f32;
    let margin_v = view.settings.grid_margin_vertical as f32;
    let grid_left = grid_area.left() + margin_h;
    let grid_top = grid_area.top() + margin_v;
    let grid_rect = Rect::from_min_max(
        egui::pos2(grid_left, grid_top),
        egui::pos2(
            (grid_area.right() - margin_h).max(grid_left),
            (grid_area.bottom() - margin_v).max(grid_top),
        ),
    );
    grid::show_grid(ui, grid_rect, state, view, events);
    calendar::show_calendar(ui, state, view, events);
    settings::show_settings(ui, state, view, events);
    theme_editor::show_theme_editor(ui, state, view, events);
}

pub fn show_modal(ui: &mut Ui, view: &View, state: &mut UiState, events: &mut Vec<UiEvent>) {
    let colors = view.colors;
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 0.0, colors.background);
    let line_h = line_height(ui);
    let center = rect.center();
    let mut y = center.y - line_h * 4.0;
    let mut lines: Vec<(String, Color32)> = Vec::new();
    let mut buttons: Vec<(&'static str, Color32)> = Vec::new();
    if let Some(prompt) = &view.folder_prompt {
        lines.push((
            "A data file already exists in that folder:".to_owned(),
            colors.text,
        ));
        lines.push((
            prompt
                .path
                .join(crate::storage::DATA_FILE)
                .display()
                .to_string(),
            colors.muted,
        ));
        lines.push((
            "Use that file or cancel? It will not be merged.".to_owned(),
            colors.text,
        ));
        buttons.push(("Use that file", colors.text));
        buttons.push(("Cancel", colors.muted));
    } else if let Some(startup) = &view.startup {
        match startup {
            StartupView::Corrupt => {
                lines.push((
                    "Could not read the planner data file.".to_owned(),
                    colors.danger,
                ));
                lines.push((
                    "Retry, or start fresh (the old file is renamed, not deleted).".to_owned(),
                    colors.text,
                ));
                buttons.push(("Retry", colors.text));
                buttons.push(("Start fresh", colors.danger));
            }
            StartupView::NewerVersion(v) => {
                lines.push((
                    format!("The data file is from a newer version (version {v})."),
                    colors.danger,
                ));
                lines.push((
                    "This copy will not overwrite it. Update the app or retry.".to_owned(),
                    colors.text,
                ));
                buttons.push(("Retry", colors.text));
            }
            StartupView::MissingFolder(path) => {
                lines.push(("The data folder is missing:".to_owned(), colors.danger));
                lines.push((path.display().to_string(), colors.muted));
                lines.push(("Retry or choose another folder.".to_owned(), colors.text));
                buttons.push(("Retry", colors.text));
                buttons.push(("Choose folder…", colors.text));
            }
        }
    }
    if let Some(error) = &view.banners.error_message {
        lines.push((error.clone(), colors.danger));
    }
    for (line, color) in &lines {
        let w = text_width(ui, line);
        paint_text(
            ui.painter(),
            egui::pos2(center.x - w / 2.0, y),
            line,
            *color,
        );
        y += line_h + 8.0;
    }
    let total_w: f32 = buttons.iter().map(|(l, _)| text_width(ui, l)).sum::<f32>()
        + 32.0 * buttons.len().saturating_sub(1) as f32;
    let mut x = center.x - total_w / 2.0;
    for (i, (label, color)) in buttons.iter().enumerate() {
        let w = text_width(ui, label);
        let resp = label_button(
            ui,
            egui::pos2(x, y),
            ("modal_btn", i, *label),
            label,
            *color,
            colors.selected,
        );
        if resp.clicked() {
            match *label {
                "Retry" => events.push(UiEvent::RetryStartup),
                "Start fresh" => events.push(UiEvent::StartFresh),
                "Choose folder…" => events.push(UiEvent::ChooseFolder),
                "Use that file" => events.push(UiEvent::UseExistingFolderFile),
                "Cancel" => events.push(UiEvent::CancelFolderPrompt),
                _ => {}
            }
        }
        x += w + 32.0;
    }
    let _ = state;
}
