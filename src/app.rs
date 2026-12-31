use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::{Local, NaiveDate};
use eframe::Storage;
use eframe::egui::{self, Context, Popup};
use tracing::{error, info, warn};

use crate::action::{self, Action};
use crate::dates;
use crate::model::{Store, Task, normalize_title};
use crate::settings::{InputTarget, MAX_GRID_MARGIN, MIN_GRID_MARGIN, Settings};
use crate::storage::{self, AppDirs, LoadError, Loaded};
use crate::ui::theme::{self, ThemeColors};
use crate::ui::{
    self, CellId, FolderPromptView, PausedView, Selection, StartupView, UiEvent, UiState, View,
};

#[derive(Clone, Debug, PartialEq, Eq)]
enum PauseReason {
    Unreadable,
    NewerVersion(u32),
}

#[derive(Clone, Debug)]
enum StartupState {
    Corrupt,
    NewerVersion(u32),
    MissingFolder(PathBuf),
}

#[derive(Clone, Debug)]
struct FolderPromptState {
    path: PathBuf,
    from_startup: bool,
}

pub struct PlannerApp {
    dirs: AppDirs,
    store: Store,
    settings: Settings,
    viewed_focus: NaiveDate,
    today: NaiveDate,
    data_folder: PathBuf,
    last_hash: Option<u64>,
    pending: Vec<Action>,
    undo_stack: Vec<Action>,
    redo_stack: Vec<Action>,
    ui_state: UiState,
    failed_save: Option<String>,
    paused: Option<PauseReason>,
    paused_dismissed: bool,
    theme_error: Option<String>,
    dismissed_theme_error: Option<String>,
    error_message: Option<String>,
    replay_notice: Option<String>,
    input_notice: Option<String>,
    input_notice_until: Option<Instant>,
    startup: Option<StartupState>,
    folder_prompt: Option<FolderPromptState>,
    colors: ThemeColors,
    system_dark: bool,
    was_focused: bool,
    last_pause_check: Instant,
}

impl PlannerApp {
    pub fn new(cc: &eframe::CreationContext<'_>, dirs: AppDirs) -> Self {
        let mut settings = Settings::load(cc.storage);
        settings.sanitize();
        let data_folder = dirs.data_folder(settings.data_folder.as_deref());
        let today = Local::now().date_naive();
        let mut store = Store::new();
        let mut last_hash = None;
        let mut startup = None;
        let mut first_run = false;

        if !data_folder.exists() {
            if settings.data_folder.is_none() && !settings.initialized {
                if std::fs::create_dir_all(&data_folder).is_err() {
                    startup = Some(StartupState::MissingFolder(data_folder.clone()));
                } else {
                    first_run = true;
                }
            } else {
                startup = Some(StartupState::MissingFolder(data_folder.clone()));
            }
        } else {
            match storage::load_data(&data_folder.join(storage::DATA_FILE)) {
                Ok(loaded) => {
                    store = loaded.store;
                    last_hash = Some(loaded.hash);
                }
                Err(LoadError::Missing) => {
                    first_run = true;
                }
                Err(LoadError::Unreadable(message)) => {
                    error!("data file unreadable at launch: {message}");
                    startup = Some(StartupState::Corrupt);
                }
                Err(LoadError::NewerVersion(version)) => {
                    error!("data file has newer version {version}");
                    startup = Some(StartupState::NewerVersion(version));
                }
            }
        }

        settings.initialized = true;
        if let Err(error) = theme::ensure_example_theme(&dirs.themes_dir()) {
            warn!("could not write example theme: {error}");
        }
        let system_dark = matches!(cc.egui_ctx.system_theme(), Some(egui::Theme::Dark));
        let mut ui_state = UiState::default();
        if first_run {
            ui_state.pending_focus = Some(ui::input_bar_id());
        }

        let mut app = Self {
            dirs,
            store,
            settings,
            viewed_focus: today,
            today,
            data_folder,
            last_hash,
            pending: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            ui_state,
            failed_save: None,
            paused: None,
            paused_dismissed: false,
            theme_error: None,
            dismissed_theme_error: None,
            error_message: None,
            replay_notice: None,
            input_notice: None,
            input_notice_until: None,
            startup,
            folder_prompt: None,
            colors: ThemeColors::light(),
            system_dark,
            was_focused: false,
            last_pause_check: Instant::now(),
        };
        app.reload_theme(&cc.egui_ctx);
        if first_run {
            info!("first run, starting with empty planner");
        } else if app.startup.is_none() {
            info!("loaded {} tasks", app.store.tasks.len());
        }
        app
    }

    fn data_path(&self) -> PathBuf {
        self.data_folder.join(storage::DATA_FILE)
    }

    fn themes_dir(&self) -> PathBuf {
        self.dirs.themes_dir()
    }

    fn on_focus(&mut self, ctx: &Context) {
        self.reload_theme(ctx);
        if self.paused.is_some() {
            self.check_paused();
        } else if self.startup.is_none() {
            self.check_external_change();
        }
    }

    fn reload_theme(&mut self, ctx: &Context) {
        let system_dark = match ctx.system_theme() {
            Some(egui::Theme::Dark) => true,
            Some(egui::Theme::Light) => false,
            None => self.system_dark,
        };
        self.system_dark = system_dark;
        let loaded = theme::resolve_theme(&self.settings.theme, &self.themes_dir(), system_dark);
        self.colors = loaded.colors;
        match loaded.error {
            Some(error) => {
                if self.dismissed_theme_error.as_deref() == Some(error.as_str()) {
                    self.theme_error = None;
                } else {
                    self.theme_error = Some(error);
                }
            }
            None => {
                self.theme_error = None;
                self.dismissed_theme_error = None;
            }
        }
        theme::apply_style(ctx, self.colors);
    }

    fn tick(&mut self, ctx: &Context) {
        let now_date = Local::now().date_naive();
        if now_date != self.today {
            self.today = now_date;
            info!("date changed to {now_date}");
        }
        let focused = ctx.input(|i| i.focused);
        if focused && !self.was_focused {
            self.on_focus(ctx);
        }
        self.was_focused = focused;

        if self.paused.is_some() && self.last_pause_check.elapsed() >= Duration::from_secs(5) {
            self.last_pause_check = Instant::now();
            self.check_paused();
        }
        if let Some(until) = self.input_notice_until
            && Instant::now() >= until
        {
            self.input_notice = None;
            self.input_notice_until = None;
        }
        if let Some(dark) = ctx.system_theme().map(|theme| theme == egui::Theme::Dark)
            && dark != self.system_dark
        {
            self.reload_theme(ctx);
        }
        ctx.request_repaint_after(Duration::from_secs(1));
    }

    fn paused_view(&self) -> Option<PausedView> {
        self.paused.as_ref().map(|reason| match reason {
            PauseReason::Unreadable => PausedView::Unreadable,
            PauseReason::NewerVersion(version) => PausedView::NewerVersion(*version),
        })
    }

    fn overdue_count(&self) -> usize {
        self.store
            .tasks
            .iter()
            .filter(|task| {
                !task.completed && task.assigned_date.is_some_and(|date| date < self.today)
            })
            .count()
    }

    fn rollover_visible_count(&self) -> usize {
        if self.settings.rollover_dismissed == Some(self.today) {
            0
        } else {
            self.overdue_count()
        }
    }

    fn startup_view(&self) -> Option<StartupView> {
        self.startup.as_ref().map(|state| match state {
            StartupState::Corrupt => StartupView::Corrupt,
            StartupState::NewerVersion(version) => StartupView::NewerVersion(*version),
            StartupState::MissingFolder(path) => StartupView::MissingFolder(path.clone()),
        })
    }

    fn handle_events(&mut self, ctx: &Context, events: Vec<UiEvent>) {
        let mut need_save = false;
        for event in events {
            match event {
                UiEvent::ShowWeek(date) => {
                    self.viewed_focus = date;
                    self.ui_state.selection = None;
                }
                UiEvent::Today => {
                    self.viewed_focus = self.today;
                    self.ui_state.selection = None;
                }
                UiEvent::ShiftWeek(delta) => {
                    self.viewed_focus += chrono::Duration::days(delta * 7);
                    self.ui_state.selection = None;
                }
                UiEvent::AddQuick { title, cell } => {
                    need_save |= self.add_task(&title, cell);
                }
                UiEvent::AddCell { cell, title } => {
                    need_save |= self.add_task(&title, cell);
                }
                UiEvent::CommitTitle { id, title } => {
                    if let Some(task) = self.store.find(id).cloned() {
                        let action = Action::Edit {
                            id,
                            title,
                            note: task.note,
                        };
                        need_save |= self.do_new_action(action);
                    }
                }
                UiEvent::CommitNote { id, note } => {
                    if let Some(task) = self.store.find(id).cloned() {
                        let action = Action::Edit {
                            id,
                            title: task.title,
                            note,
                        };
                        need_save |= self.do_new_action(action);
                    }
                }
                UiEvent::Delete(id) => {
                    if self
                        .ui_state
                        .editor
                        .as_ref()
                        .is_some_and(|e| e.task_id == id)
                    {
                        self.ui_state.editor = None;
                    }
                    if matches!(self.ui_state.selection, Some(Selection::Task(selected)) if selected == id)
                    {
                        if let Some(task) = self.store.find(id) {
                            let display = self.store.display_tasks_in_cell(task.assigned_date);
                            let pos = display.iter().position(|t| t.id == id);
                            self.ui_state.selection = pos.and_then(|p| {
                                if p + 1 < display.len() {
                                    Some(Selection::Task(display[p + 1].id))
                                } else if p > 0 {
                                    Some(Selection::Task(display[p - 1].id))
                                } else {
                                    None
                                }
                            });
                        } else {
                            self.ui_state.selection = None;
                        }
                    }
                    need_save |= self.do_new_action(Action::Delete(id));
                }
                UiEvent::ToggleCompleted(id) => {
                    if let Some(task) = self.store.find(id) {
                        let action = Action::SetCompleted {
                            id,
                            completed: !task.completed,
                        };
                        need_save |= self.do_new_action(action);
                    }
                }
                UiEvent::MoveToCell { id, cell } => {
                    if let Some(task) = self.store.find(id)
                        && task.assigned_date != cell.to_option()
                        && let Some(action) =
                            action::move_task_to_end(&self.store, id, cell.to_option())
                    {
                        need_save |= self.do_new_action(action);
                    }
                }
                UiEvent::MoveTaskRaw { id, to, position } => {
                    need_save |= self.do_new_action(Action::Move { id, to, position });
                }
                UiEvent::Reorder { id, delta } => {
                    if let Some(action) = action::move_within_group(&self.store, id, delta) {
                        need_save |= self.do_new_action(action);
                    }
                }
                UiEvent::MoveToDate { id, date } => {
                    if let Some(action) = action::move_task_to_end(&self.store, id, date) {
                        need_save |= self.do_new_action(action);
                    }
                }
                UiEvent::Undo => {
                    need_save |= self.do_undo();
                }
                UiEvent::Redo => {
                    need_save |= self.do_redo();
                }
                UiEvent::MoveRollover(target) => {
                    let to = match target {
                        InputTarget::Today => Some(self.today),
                        InputTarget::Inbox => None,
                    };
                    if let Some(action) = action::rollover_action(&self.store, self.today, to) {
                        need_save |= self.do_new_action(action);
                    }
                }
                UiEvent::DismissRollover => {
                    self.settings.rollover_dismissed = Some(self.today);
                }
                UiEvent::DismissPaused => {
                    self.paused_dismissed = true;
                }
                UiEvent::OverwriteBadFile => {
                    self.overwrite_bad_file();
                }
                UiEvent::DismissError => {
                    self.error_message = None;
                }
                UiEvent::DismissThemeError => {
                    self.dismissed_theme_error = self.theme_error.take();
                }
                UiEvent::DismissReplayNotice => {
                    self.replay_notice = None;
                }
                UiEvent::DismissInputNotice => {
                    self.input_notice = None;
                    self.input_notice_until = None;
                }
                UiEvent::RetryStartup => {
                    self.retry_startup();
                }
                UiEvent::StartFresh => {
                    self.start_fresh();
                }
                UiEvent::ChooseFolder | UiEvent::PickDataFolder => {
                    self.pick_data_folder();
                }
                UiEvent::UseExistingFolderFile => {
                    self.use_existing_folder_file();
                }
                UiEvent::CancelFolderPrompt => {
                    self.folder_prompt = None;
                }
                UiEvent::SetWeekStart(day) => {
                    self.settings.week_start = day;
                    let selected_cell = match self.ui_state.selection {
                        Some(Selection::Cell(cell)) => Some(cell),
                        Some(Selection::Task(id)) => self
                            .store
                            .find(id)
                            .map(|task| CellId::from_option(task.assigned_date)),
                        None => None,
                    };
                    if let Some(cell) = selected_cell
                        && !self.cell_is_visible(cell)
                    {
                        self.ui_state.selection = None;
                    }
                }
                UiEvent::SetInputTarget(target) => {
                    self.settings.input_target = target;
                }
                UiEvent::SetTheme(choice) => {
                    self.settings.theme = choice;
                    self.reload_theme(ctx);
                }
                UiEvent::SetBackupInterval(interval) => {
                    self.settings.backup_interval = interval;
                }
                UiEvent::SetBackupsKeep(keep) => {
                    self.settings.backups_to_keep = keep.clamp(1, 100) as u32;
                }
                UiEvent::SetGridMarginHorizontal(margin) => {
                    self.settings.grid_margin_horizontal =
                        margin.clamp(MIN_GRID_MARGIN, MAX_GRID_MARGIN);
                }
                UiEvent::SetGridMarginVertical(margin) => {
                    self.settings.grid_margin_vertical =
                        margin.clamp(MIN_GRID_MARGIN, MAX_GRID_MARGIN);
                }
                UiEvent::OpenCalendar => {
                    if Popup::is_id_open(ctx, ui::calendar_popup_id()) {
                        Popup::close_id(ctx, ui::calendar_popup_id());
                        self.ui_state.calendar = None;
                    } else {
                        ui::calendar::open_state(
                            ctx,
                            &mut self.ui_state,
                            self.settings.week_start,
                            self.viewed_focus,
                            None,
                        );
                    }
                }
                UiEvent::OpenMoveToDate(id) => {
                    self.ui_state.selection = Some(Selection::Task(id));
                    ui::calendar::open_state(
                        ctx,
                        &mut self.ui_state,
                        self.settings.week_start,
                        self.viewed_focus,
                        Some(id),
                    );
                }
            }
        }
        if need_save {
            self.attempt_save();
        }
        if let Some(Selection::Task(id)) = self.ui_state.selection
            && self.store.find(id).is_none()
        {
            self.ui_state.selection = None;
        }
        if let Some(editor) = &self.ui_state.editor
            && self.store.find(editor.task_id).is_none()
        {
            self.ui_state.editor = None;
        }
    }

    fn cell_is_visible(&self, cell: CellId) -> bool {
        match cell {
            CellId::Inbox => true,
            CellId::Date(date) => self.viewed_dates().contains(&date),
        }
    }

    fn viewed_dates(&self) -> [NaiveDate; 7] {
        dates::week_dates(self.viewed_focus, self.settings.week_start)
    }

    fn add_task(&mut self, title: &str, cell: CellId) -> bool {
        let normalized = normalize_title(title);
        if normalized.is_empty() {
            return false;
        }
        let position = self.store.next_position_in_cell(cell.to_option());
        let task = Task::new(&normalized, cell.to_option(), position);
        let id = task.id;
        let changed = self.do_new_action(Action::Insert(task));
        if changed {
            if self.cell_is_visible(cell) {
                self.ui_state.pending_scroll_task = Some((cell, id));
            }
            if let CellId::Date(date) = cell
                && date == self.today
                && !self.cell_is_visible(cell)
            {
                let message = format!("Added to Today ({})", dates::format_day_short(self.today));
                self.input_notice = Some(message);
                self.input_notice_until = Some(Instant::now() + Duration::from_secs(5));
            }
        }
        changed
    }

    fn do_new_action(&mut self, action: Action) -> bool {
        let before = self.store.clone();
        let inverse = action::apply(&mut self.store, action.clone());
        if self.store == before {
            return false;
        }
        self.pending.push(action);
        self.undo_stack.push(inverse);
        if self.undo_stack.len() > 50 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        true
    }

    fn do_undo(&mut self) -> bool {
        let Some(action) = self.undo_stack.pop() else {
            return false;
        };
        let before = self.store.clone();
        let inverse = action::apply(&mut self.store, action.clone());
        if self.store == before {
            return false;
        }
        self.redo_stack.push(inverse);
        self.pending.push(action);
        true
    }

    fn do_redo(&mut self) -> bool {
        let Some(action) = self.redo_stack.pop() else {
            return false;
        };
        let before = self.store.clone();
        let inverse = action::apply(&mut self.store, action.clone());
        if self.store == before {
            return false;
        }
        self.undo_stack.push(inverse);
        if self.undo_stack.len() > 50 {
            self.undo_stack.remove(0);
        }
        self.pending.push(action);
        true
    }

    fn set_paused(&mut self, reason: PauseReason) {
        if self.paused.as_ref() != Some(&reason) {
            warn!("saving paused: {reason:?}");
            self.paused_dismissed = false;
        }
        self.paused = Some(reason);
    }

    fn attempt_save(&mut self) {
        if self.startup.is_some() || self.paused.is_some() {
            return;
        }
        let path = self.data_path();
        match storage::load_data(&path) {
            Ok(loaded) => {
                if self.last_hash != Some(loaded.hash) {
                    let dropped = self.reload_and_replay(loaded);
                    if dropped > 0 {
                        self.replay_notice = Some(format!(
                            "{dropped} unsaved change(s) could not be re-applied because their tasks no longer exist."
                        ));
                    }
                }
            }
            Err(LoadError::Missing) => {
                if self.last_hash.is_some() {
                    self.set_paused(PauseReason::Unreadable);
                    return;
                }
            }
            Err(LoadError::Unreadable(_)) => {
                self.set_paused(PauseReason::Unreadable);
                return;
            }
            Err(LoadError::NewerVersion(version)) => {
                self.set_paused(PauseReason::NewerVersion(version));
                return;
            }
        }
        let now = Local::now().naive_local();
        if let Err(error) = storage::create_backup_if_due(
            &path,
            &self.dirs.backups_dir(),
            self.settings.backup_interval,
            self.settings.backups_to_keep,
            now,
        ) {
            warn!("could not create backup: {error}");
        }
        match storage::write_data(&path, &self.store) {
            Ok(hash) => {
                self.last_hash = Some(hash);
                self.pending.clear();
                self.failed_save = None;
                info!("saved {} tasks", self.store.tasks.len());
            }
            Err(error) => {
                error!("save failed: {error}");
                self.failed_save = Some(error.to_string());
            }
        }
    }

    fn reload_and_replay(&mut self, loaded: Loaded) -> usize {
        self.store = loaded.store;
        self.last_hash = Some(loaded.hash);
        self.undo_stack.clear();
        self.redo_stack.clear();
        let pending = std::mem::take(&mut self.pending);
        let mut dropped = 0usize;
        let mut kept = Vec::new();
        for action in pending {
            if let Some(action) = replay_action(&mut self.store, action, &mut dropped) {
                kept.push(action);
            }
        }
        self.pending = kept;
        if let Some(Selection::Task(id)) = self.ui_state.selection
            && self.store.find(id).is_none()
        {
            self.ui_state.selection = None;
        }
        dropped
    }

    fn check_external_change(&mut self) {
        if self.startup.is_some() {
            return;
        }
        let path = self.data_path();
        match storage::load_data(&path) {
            Ok(loaded) => {
                if self.last_hash != Some(loaded.hash) {
                    info!("external change detected, reloading");
                    let dropped = self.reload_and_replay(loaded);
                    if dropped > 0 {
                        self.replay_notice = Some(format!(
                            "{dropped} unsaved change(s) could not be re-applied because their tasks no longer exist."
                        ));
                    }
                    if !self.pending.is_empty() {
                        self.attempt_save();
                    }
                }
            }
            Err(LoadError::Missing) => {
                if self.last_hash.is_some() {
                    self.set_paused(PauseReason::Unreadable);
                }
            }
            Err(LoadError::Unreadable(_)) => {
                self.set_paused(PauseReason::Unreadable);
            }
            Err(LoadError::NewerVersion(version)) => {
                self.set_paused(PauseReason::NewerVersion(version));
            }
        }
    }

    fn check_paused(&mut self) {
        if self.paused.is_none() || self.startup.is_some() {
            return;
        }
        let path = self.data_path();
        match storage::load_data(&path) {
            Ok(loaded) => {
                info!("data file readable again, resuming");
                let dropped = self.reload_and_replay(loaded);
                if dropped > 0 {
                    self.replay_notice = Some(format!(
                        "{dropped} held change(s) could not be re-applied because their tasks no longer exist."
                    ));
                }
                self.paused = None;
                self.paused_dismissed = false;
                if !self.pending.is_empty() {
                    self.attempt_save();
                }
            }
            Err(LoadError::Unreadable(_)) => {
                self.set_paused(PauseReason::Unreadable);
            }
            Err(LoadError::NewerVersion(version)) => {
                self.set_paused(PauseReason::NewerVersion(version));
            }
            Err(LoadError::Missing) => {}
        }
    }

    fn overwrite_bad_file(&mut self) {
        if !matches!(self.paused, Some(PauseReason::Unreadable)) {
            return;
        }
        let path = self.data_path();
        let now = Local::now().naive_local();
        if path.exists() {
            match storage::copy_bad_file(&path, &self.dirs.backups_dir(), now) {
                Ok(copy) => info!("copied unreadable data file to {}", copy.display()),
                Err(error) => {
                    error!("could not copy unreadable file: {error}");
                    self.failed_save = Some(format!("could not copy unreadable file: {error}"));
                    return;
                }
            }
        }
        match storage::write_data(&path, &self.store) {
            Ok(hash) => {
                self.last_hash = Some(hash);
                self.pending.clear();
                self.failed_save = None;
                self.paused = None;
                self.paused_dismissed = false;
                info!("overwrote unreadable data file with in-memory copy");
            }
            Err(error) => {
                error!("overwrite failed: {error}");
                self.failed_save = Some(error.to_string());
            }
        }
    }

    fn retry_startup(&mut self) {
        let Some(startup) = self.startup.clone() else {
            return;
        };
        match startup {
            StartupState::MissingFolder(path) => {
                if !path.exists() {
                    return;
                }
                self.reload_initial();
            }
            StartupState::Corrupt | StartupState::NewerVersion(_) => {
                self.reload_initial();
            }
        }
    }

    fn reload_initial(&mut self) {
        if !self.data_folder.exists() {
            self.startup = Some(StartupState::MissingFolder(self.data_folder.clone()));
            return;
        }
        match storage::load_data(&self.data_path()) {
            Ok(loaded) => {
                self.store = loaded.store;
                self.last_hash = Some(loaded.hash);
                self.pending.clear();
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.paused = None;
                self.paused_dismissed = false;
                self.failed_save = None;
                self.startup = None;
                self.error_message = None;
                info!("loaded {} tasks", self.store.tasks.len());
            }
            Err(LoadError::Missing) => {
                self.store = Store::new();
                self.last_hash = None;
                self.pending.clear();
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.paused = None;
                self.startup = None;
                self.error_message = None;
                self.ui_state.pending_focus = Some(ui::input_bar_id());
                info!("first run, starting with empty planner");
            }
            Err(LoadError::Unreadable(_)) => {
                self.startup = Some(StartupState::Corrupt);
            }
            Err(LoadError::NewerVersion(version)) => {
                self.startup = Some(StartupState::NewerVersion(version));
            }
        }
    }

    fn start_fresh(&mut self) {
        if !matches!(self.startup, Some(StartupState::Corrupt)) {
            return;
        }
        let path = self.data_path();
        if path.exists() {
            let stamp = Local::now().format("%Y-%m-%d-%H%M%S").to_string();
            let mut candidate = self.data_folder.join(format!("data.corrupt-{stamp}.json"));
            let mut counter = 1;
            while candidate.exists() {
                candidate = self
                    .data_folder
                    .join(format!("data.corrupt-{stamp}-{counter}.json"));
                counter += 1;
            }
            if let Err(error) = std::fs::rename(&path, &candidate) {
                error!("could not rename corrupt data file: {error}");
                self.error_message = Some(format!("could not rename data file: {error}"));
                return;
            }
            info!("moved corrupt data file to {}", candidate.display());
        }
        self.store = Store::new();
        self.last_hash = None;
        self.pending.clear();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.paused = None;
        self.paused_dismissed = false;
        self.failed_save = None;
        self.startup = None;
        self.ui_state.selection = None;
        self.ui_state.editor = None;
        self.ui_state.pending_focus = Some(ui::input_bar_id());
        self.error_message = None;
        info!("started fresh with empty planner");
    }

    fn pick_data_folder(&mut self) {
        let Some(folder) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        self.handle_new_folder(folder);
    }

    fn handle_new_folder(&mut self, folder: PathBuf) {
        if !folder.exists() {
            self.error_message = Some("The chosen folder does not exist.".to_owned());
            return;
        }
        let from_startup = self.startup.is_some();
        if folder == self.data_folder && !from_startup {
            return;
        }
        let data_path = folder.join(storage::DATA_FILE);
        if data_path.exists() {
            self.folder_prompt = Some(FolderPromptState {
                path: folder,
                from_startup,
            });
            return;
        }
        match storage::write_data(&data_path, &self.store) {
            Ok(hash) => {
                info!(
                    "switched data folder to {} (created data file)",
                    folder.display()
                );
                self.switch_to_folder(folder, self.store.clone(), Some(hash));
            }
            Err(error) => {
                error!("could not write data to new folder: {error}");
                self.error_message = Some(format!("could not write to the new folder: {error}"));
            }
        }
    }

    fn switch_to_folder(&mut self, folder: PathBuf, store: Store, hash: Option<u64>) {
        self.settings.data_folder = if folder == self.dirs.default_data {
            None
        } else {
            Some(folder.clone())
        };
        self.data_folder = folder;
        self.store = store;
        self.last_hash = hash;
        self.pending.clear();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.paused = None;
        self.paused_dismissed = false;
        self.failed_save = None;
        self.startup = None;
        self.folder_prompt = None;
        self.error_message = None;
        self.ui_state.selection = None;
        self.ui_state.editor = None;
        self.ui_state.scroll.clear();
    }

    fn adopt_startup_folder(&mut self, folder: &std::path::Path) {
        self.settings.data_folder = if folder == self.dirs.default_data {
            None
        } else {
            Some(folder.to_path_buf())
        };
        self.data_folder = folder.to_path_buf();
        self.store = Store::new();
        self.last_hash = None;
        self.pending.clear();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.paused = None;
        self.paused_dismissed = false;
        self.failed_save = None;
        self.folder_prompt = None;
    }

    fn use_existing_folder_file(&mut self) {
        let Some(prompt) = self.folder_prompt.take() else {
            return;
        };
        match storage::load_data(&prompt.path.join(storage::DATA_FILE)) {
            Ok(loaded) => {
                info!("using existing data file in {}", prompt.path.display());
                self.switch_to_folder(prompt.path, loaded.store, Some(loaded.hash));
            }
            Err(LoadError::NewerVersion(version)) => {
                if prompt.from_startup {
                    self.adopt_startup_folder(&prompt.path);
                    self.startup = Some(StartupState::NewerVersion(version));
                } else {
                    self.error_message = Some(format!(
                        "The data file in that folder is from a newer version ({version}). It was not opened."
                    ));
                }
            }
            Err(LoadError::Unreadable(message)) => {
                if prompt.from_startup {
                    self.adopt_startup_folder(&prompt.path);
                    self.startup = Some(StartupState::Corrupt);
                } else {
                    self.error_message = Some(format!("Could not read that data file: {message}"));
                }
            }
            Err(LoadError::Missing) => {
                if prompt.from_startup {
                    self.adopt_startup_folder(&prompt.path);
                    self.startup = Some(StartupState::MissingFolder(prompt.path));
                } else {
                    self.error_message =
                        Some("That folder no longer has a data.json file.".to_owned());
                }
            }
        }
    }

    fn on_exit_save(&mut self) {
        if !self.pending.is_empty() && self.paused.is_none() && self.startup.is_none() {
            self.attempt_save();
        }
        if !self.pending.is_empty() {
            match storage::save_unsaved_copy(
                &self.dirs.backups_dir(),
                &self.store,
                Local::now().naive_local(),
            ) {
                Ok(path) => {
                    warn!("unsaved changes written to {}", path.display());
                    eprintln!("Unsaved changes written to {}", path.display());
                    let _ = rfd::MessageDialog::new()
                        .set_level(rfd::MessageLevel::Warning)
                        .set_title("Unsaved changes")
                        .set_description(format!(
                            "Saving was paused. Unsaved changes were written to:\n{}",
                            path.display()
                        ))
                        .set_buttons(rfd::MessageButtons::Ok)
                        .show();
                }
                Err(error) => {
                    error!("could not write unsaved copy: {error}");
                    eprintln!("Could not write unsaved changes: {error}");
                }
            }
        }
    }
}

impl eframe::App for PlannerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.tick(&ctx);
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, self.colors.background);

        let mut events: Vec<UiEvent> = Vec::new();
        {
            let banners = ui::BannersView {
                failed_save: self.failed_save.clone(),
                paused: self.paused_view(),
                paused_dismissed: self.paused_dismissed,
                theme_error: self.theme_error.clone(),
                error_message: self.error_message.clone(),
                replay_notice: self.replay_notice.clone(),
                input_notice: self.input_notice.clone(),
                rollover_count: self.rollover_visible_count(),
            };
            let view = View {
                store: &self.store,
                settings: &self.settings,
                colors: self.colors,
                today: self.today,
                viewed_focus: self.viewed_focus,
                themes_dir: &self.themes_dir(),
                data_folder: &self.data_folder,
                banners,
                startup: self.startup_view(),
                folder_prompt: self.folder_prompt.as_ref().map(|p| FolderPromptView {
                    path: p.path.clone(),
                }),
            };
            ui::run_ui(ui, &mut self.ui_state, &view, &mut events);
        }
        self.handle_events(&ctx, events);
        if self.input_notice.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    fn save(&mut self, storage: &mut dyn Storage) {
        self.settings.save(storage);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.on_exit_save();
    }
}

fn replay_action(store: &mut Store, action: Action, dropped: &mut usize) -> Option<Action> {
    match action {
        Action::Insert(task) => {
            if store.find(task.id).is_some() {
                return None;
            }
            let id = task.id;
            let before = store.clone();
            action::apply(store, Action::Insert(task.clone()));
            if store.find(id).is_some() && *store != before {
                Some(Action::Insert(task))
            } else {
                None
            }
        }
        Action::Edit { id, title, note } => {
            if store.find(id).is_none() {
                *dropped += 1;
                return None;
            }
            let action = Action::Edit { id, title, note };
            action::apply(store, action.clone());
            Some(action)
        }
        Action::SetCompleted { id, completed } => {
            if store.find(id).is_none() {
                *dropped += 1;
                return None;
            }
            let action = Action::SetCompleted { id, completed };
            action::apply(store, action.clone());
            Some(action)
        }
        Action::Move { id, to, position } => {
            if store.find(id).is_none() {
                *dropped += 1;
                return None;
            }
            let action = Action::Move { id, to, position };
            action::apply(store, action.clone());
            Some(action)
        }
        Action::Delete(id) => {
            if store.find(id).is_none() {
                *dropped += 1;
                return None;
            }
            let action = Action::Delete(id);
            action::apply(store, action.clone());
            Some(action)
        }
        Action::Batch(actions) => {
            let mut kept = Vec::new();
            for action in actions {
                if let Some(action) = replay_action(store, action, dropped) {
                    kept.push(action);
                }
            }
            if kept.is_empty() {
                None
            } else if kept.len() == 1 {
                kept.pop()
            } else {
                Some(Action::Batch(kept))
            }
        }
    }
}
