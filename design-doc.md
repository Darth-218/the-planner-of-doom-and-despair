# Weekly planner design doc

Dec 30, 2026 · @darth

## Scope and stack

The planner of doom and despair is, in v1, a local-first Rust desktop app for Windows, macOS and Linux, with no accounts and no sync. The app itself does no syncing, though the data folder can sit inside a synced one.

- **UI:** egui with eframe. It suits a custom 4×2 grid and popups.
- **Window:** standard and resizable. Size and position are restored on launch. No system tray.
- **Minimum window size:** 900 × 560 logical px. The grid never reflows.
- **Out of scope:** TUI, web build, reminders, tags, non-English and right-to-left text.

* **Crates:** `eframe` 0.37 ([releases](https://github.com/emilk/egui/releases)), `chrono`, `serde`, `serde_json`, `uuid`, `directories`, `rfd` (folder picker), `toml` (themes). Commit `Cargo.lock`.

## Layout and navigation

The app is one screen: a 4×2 grid of equal cells under a compact header.

| Row | Cell 1 | Cell 2 | Cell 3 | Cell 4 |
| --- | --- | --- | --- | --- |
| Top | Day 1 | Day 2 | Day 3 | Day 4 |
| Bottom | Day 5 | Day 6 | Day 7 | Inbox |

- **Weeks** start on the day set in Settings: any of the seven, Monday by default. Day 1 is that weekday.
- **Header:** `<`, week range, `>`, `Today`, calendar button, Settings button, centered as one group. The range shows both years when a week crosses one (28 Dec 2026 – 3 Jan 2027).
- **Day cells** show weekday and date. Today’s cell header is in the today color.
- **Inbox** shows every task with no date, whatever week is on screen.
- **Overflow:** each cell’s task list scrolls on its own, under a fixed cell header and above a fixed add row. Long titles wrap.
- **Today** is the local system date, rechecked at least once a minute. The viewed week does not change by itself at midnight.

### Scroll indicator

- A text line reading “↓ N more” shows below a list with hidden tasks, and “↑ N more” above. There is no scrollbar or fade.
- A newly added task is scrolled into view.
- Dragging near the top or bottom edge of a list scrolls it.

### Input bar

- A full-width text field under the header, above the rollover banner.
- Enter adds the task to the target, clears the field and keeps focus. Blank input does nothing.
- The default target is set in Settings: **Inbox** (default) or **Today**. Ctrl/Cmd+Enter adds to the other configured target.
- If a day cell (or a task on a day) is selected, the target becomes that day instead.
- The placeholder names the target, for example “Add to Inbox” or “Add to Wed 30 Dec”.
- Today means the real date, even when another week is on screen. A short notice then says where the task went.
- Ctrl/Cmd+N focuses the field. Esc clears it, and a second Esc leaves it; leaving the empty field also deselects a selected cell.

### Settings

The Settings button opens a popover. Changes apply at once.

| Setting | Values | Default |
| --- | --- | --- |
| Week starts on | Monday to Sunday | Monday |
| Input bar adds to | Inbox, Today | Inbox |
| Theme | Default, Default Light, Default Dark, any theme file | Default |
| Data folder | Any folder | App data folder |
| Back up every | 1 hour, 6 hours, 1 day, 7 days | 1 day |
| Backups to keep | 1 to 100 | 7 |
| Grid horizontal margin | 0 to 80 px, 4 px steps | 12 px |
| Grid vertical margin | 0 to 80 px, 4 px steps | 24 px |

### Calendar popup

- Opens from the calendar button or Ctrl/Cmd+G, on the month of the viewed week’s first day.
- Month grid starts on the chosen week start and has its own month arrows. Adjacent-month days are clickable.
- Hovering a day highlights its whole week row. Clicking shows that week and closes the popup.
- Esc or an outside click closes it without changing the week.
- Days with at least one incomplete task are in the notice color.

## Data model and task behavior

A task’s cell is set by `assigned_date`, and its order within the cell by `position`.

```rust
struct Task {
    id: Uuid,
    title: String,                    // trimmed, never empty
    note: String,                     // plain text, may be empty
    completed: bool,
    assigned_date: Option<NaiveDate>, // None = Inbox
    position: u32,                    // 0..n-1 within its cell
}
```

### Ordering

- A cell lists incomplete tasks first, then completed ones, each group by `position`.
- Completing or reopening a task does not change `position`.
- Positions are renumbered 0..n-1 after every create, move or delete.
- New tasks get the last `position`, so they appear after the other incomplete tasks.

### Actions

| Action | Rule |
| --- | --- |
| Create | Add row at the bottom of each cell. Enter saves and keeps the input open. Esc cancels. Blank titles are discarded. |
| Edit title | Click the text. Enter or focus loss saves, Esc cancels. A blank result keeps the old title. |
| Edit note | A \* after the title marks a note. Clicking it, or pressing N, opens an editor under the title. Enter adds a line. Ctrl/Cmd+Enter or focus loss saves, Esc cancels. |
| Complete | A text checkbox, \[ \] or \[x\]. Click the checkbox or press Space; a completed task turns the muted color and sinks. |
| Delete | `×` shown on hover. Immediate, no prompt, undoable. |
| Drag | Reorders within a cell or moves to another visible cell. Dropping on Inbox clears the date. A drop outside a cell cancels. |

- A dragged task stays in its completed or incomplete group; the drop index is clamped to that group.
- Right-click a task and choose “Move to date…” to open the calendar. Picking a day, or its Inbox button, moves the task to the end of its group there. The viewed week stays put, and the move is one undo step.
- Unfinished tasks stay on their original date. They move only through the rollover banner.

### Rollover banner

- Appears above the grid, at launch or when the date changes, if any incomplete task is dated before today.
- Reads “N unfinished tasks from earlier days” with **Move to Today**, **Move to Inbox** and **Dismiss**.
- Both moves take every such task, ordered by old date then position, to the end of the target’s incomplete group.
- Dismiss hides the banner until the next calendar day, even after a restart.
- A rollover is one undo step. Completed tasks never move.

## Storage, saving and undo

All tasks live in one JSON file, written atomically after every committed change.

- **Path:** `data.json` in the chosen data folder. The default is `ProjectDirs::from("", "", "The planner of doom and despair").data_dir()`.
- **Format:** `{ "version": 1, "tasks": [Task] }`, dates as `YYYY-MM-DD`.
- **Atomic write:** write a temp file in the same folder, fsync, then rename over `data.json`.
- **Single instance:** a lock file in the local app folder, never the synced one, stops a second copy on the same computer.
- **Unreadable file at launch:** leave it in place and offer **Retry** or **Start fresh**. Only Start fresh renames it to `data.corrupt-<timestamp>.json`.
- **Newer `version`:** show an error and never write to the file.
- **Failed save:** keep changes in memory, show a banner, retry on the next change and on exit.
- **Settings:** window geometry, theme, week start, input target, data folder path, grid margins, backup settings and banner dismissal date use eframe persistence, local to each computer.

### Data folder

- The data folder setting opens a native folder picker.
- If the new folder has no `data.json`, the current data is copied there. The old file stays.
- If it already has one, ask **Use that file** or **Cancel**. Files are never merged.
- Changing folder clears the undo history.
- If the folder is missing at launch, offer **Retry** or **Choose folder**. Never start an empty file silently.

### Changes from outside the app

- On window focus and before every write, compare `data.json` with a hash of what was last read or written.
- If it differs and reads correctly, reload it and clear the undo history.
- A change waiting to be saved is then re-applied by task `id`. If that task is gone, drop the change and show a banner.
- Sync-tool conflict copies are ignored.

### Bad file while the app is open

If the changed file is unreadable or has a newer `version`, the app pauses saving and never renames or overwrites it on its own.

- Tasks stay on screen and editable. Unsaved changes are held in memory.
- A banner says saving is paused. The app rechecks every 5 seconds and on focus.
- Once the file reads correctly, load it and re-apply the held changes by task `id`.
- For an unreadable file, the banner offers **Overwrite with my copy**. It first copies the bad file to the local `backups` folder.
- For a newer version, the banner says to update the app and offers no overwrite.
- On quit while paused, unsaved work is written to `backups/unsaved-<timestamp>.json`, and a notice gives its path.

### Backups

- Before a write, copy `data.json` to `backups/data-YYYY-MM-DD-HHMMSS.json` if a backup is due.
- A backup is due when none exists or the newest is older than the **Back up every** setting. Day settings count calendar days, hour settings count elapsed time.
- After each new backup, delete the oldest beyond **Backups to keep**. Lowering the number deletes nothing until then.
- `unsaved-*` files and copies of bad files are never counted or deleted.
- The `backups` folder is in the local app folder, never the synced one.
- To restore, quit the app and copy a backup over `data.json`. There is no restore screen in v1.

### Undo and redo

- Ctrl/Cmd+Z undoes and Ctrl/Cmd+Shift+Z redoes, up to 50 actions.
- One action is one create, edit, completion toggle, delete, move or rollover.
- A new action clears the redo stack. The history is lost on exit.
- While a text field has focus, these keys act on the text only.
- Undo and redo save like any other change.

## Shortcuts

| Key | Action (when no text field has focus) |
| --- | --- |
| Ctrl/Cmd+G | Open calendar popup |
| Left / Right | Previous / next week |
| T | Jump to this week |
| Esc | Close popup |

## Visual spec

The app is plain monospace text, and visual states are shown only by changing font color.

| Color key | Default Light | Default Dark | Used for |
| --- | --- | --- | --- |
| background | #FFFFFF | #121212 | Window and popups |
| line | #CCCCCC | #333333 | Cell dividers and popup edges |
| text | #1A1A1A | #E0E0E0 | All normal text |
| muted | #666666 | #999999 | Completed tasks, notes, placeholders, “N more” |
| today | #0B5FD0 | #6EA8FE | Today’s header and calendar day |
| selected | #8A4B00 | #E5C07B | Selected or dragged task, focused control, hovered week |
| notice | #6B5900 | #D7BA7D | Banners, days with open tasks |
| danger | #B00020 | #F97066 | Errors, hovered delete |

- **Font:** egui’s built-in monospace, one size (14) and one weight everywhere. Nothing is bundled.
- **Shapes:** straight 1 px dividers only. No rounded corners, shadows, fills, rings or animations.
- **Controls:** plain text. Delete is `×`, and text fields are a `>` prompt with a cursor.
- **Drag:** a `----` line in the selected color marks the drop position.
- **Color priority:** selected, then today, then the others. A selected empty cell colors its header.
- **Spacing (logical px):** window padding 12, grid horizontal/vertical margins configurable (defaults 12/24), cell padding 8.
- **App icon:** a 4×2 grid in the today color, from a 1024 × 1024 PNG.

### Custom themes

A theme is a TOML file that sets colors. The font and layout are the same in every theme.

```toml
# themes/amber.toml
base = "dark"          # "light" or "dark": supplies any missing color

[colors]
text = "#FFB000"
muted = "#8A6200"
today = "#FFD866"
```

- **Location:** `themes/` in the local app folder. An `example.toml` is written there on first run.
- **Choosing:** Settings lists the files by name. **Default** follows the system light or dark mode.
- **Editing:** by hand in any text editor. Changes load when the app window regains focus.
- **Errors:** a missing file, bad TOML or a bad `#RRGGBB` value shows a banner and uses Default. Unknown keys are ignored.

## Keyboard use

Every task action works without a mouse. One task or one empty cell can be selected, and these keys apply when no text field has focus.

| Key | Action |
| --- | --- |
| Tab / Shift+Tab | Select next / previous cell |
| Up / Down | Select previous / next task in the cell |
| A | Add a task in the selected cell |
| Enter | Edit title |
| N | Edit note |
| Space | Complete or reopen |
| Delete or Backspace | Delete, then select the next task, else the previous |
| Alt+Up / Alt+Down | Reorder within the completed or incomplete group |
| 1 to 7 | Move to Day 1 to Day 7 of the viewed week |
| 0 | Move to Inbox |
| M | Move to date |

- Left / Right always change week and clear the selection.
- Ctrl/Cmd+N focuses the input bar; if a day is selected, the input bar targets that day.
- In the calendar popup, arrows move by day or week, Page Up / Down change month and Enter picks.
- Esc does one thing per press, in this order: close a popup or menu, cancel a drag, handle the focused text field, clear the selection. In a non-empty input bar or add field, the first press only clears it. Leaving an empty input bar or add field also deselects the matching selected cell.

## Edge cases

- **Length:** titles stop at 500 characters and notes at 10,000.
- **Multi-line paste:** in a title or the input bar, line breaks become spaces and make one task.
- **First run:** an empty grid with the input bar focused. No tutorial or sample tasks.
- **Banners:** one per type, errors above rollover. All can be dismissed except failed save, which clears on success.
- **Midnight:** an open editor or drag is not interrupted by the date change.
- **Loading:** gaps or ties in `position` are repaired by ordering on position, then `id`. Duplicate ids or invalid fields make the file unreadable.

## Code structure

Only `action::apply` changes tasks, so saving and undo share one path.

```text
src/
  main.rs       startup, lock, window
  app.rs        eframe App, UI state, undo and redo stacks
  model.rs      Task, Store, ordering
  action.rs     Action, apply
  dates.rs      week and month math
  storage.rs    load, save, change detection, backups
  settings.rs   persisted settings
  ui/           header, grid, cell, calendar, input_bar,
                settings, banner, theme
```

```rust
enum Action {
    Insert(Task),                    // at task.position
    Delete(Uuid),
    Edit { id: Uuid, title: String, note: String },
    SetCompleted { id: Uuid, completed: bool },
    Move { id: Uuid, to: Option<NaiveDate>, position: u32 },
    Batch(Vec<Action>),              // rollover
}

fn apply(store: &mut Store, action: Action) -> Action; // returns the inverse
```

- `model`, `action` and `dates` do not depend on egui. Today’s date is passed in, so tests can fix it.
- A successful `apply` is followed by a save. The inverse goes on the undo stack.

## Shipping and testing

- **Packages:** built with `cargo-packager`: NSIS installer for Windows, universal DMG for macOS, AppImage for Linux.
- **Signing:** none in v1, so Windows and macOS will warn on first launch.
- **Updates:** manual download. No auto-update.
- **Logging:** `tracing` with daily files in the local app folder, 7 kept. Task titles and notes are never logged.
- **Tests:** unit tests for model, actions, dates and storage. Each phase’s criteria are checked by hand.
- **CI:** GitHub Actions runs format, Clippy and tests on all three systems.

## Build phases

Build in five phases, in order. A phase is done when all its criteria pass and earlier ones still do.

### Phase 1: Grid, tasks and saving

Build the window, the 4×2 grid with Monday start, `<` `>` `Today`, create, edit title, complete, delete, ordering and safe JSON storage in the default folder. The default monospace look ships here, with colors read from one theme structure.

- [ ] On 30 Dec 2026 the grid shows 28 Dec 2026 to 3 Jan 2027, with Wed 30 in the today color.
- [ ] Inbox contents are identical in every week.
- [ ] Completing then reopening a task returns it to its former place.
- [ ] Blank new titles are discarded, and a blank edit keeps the old title.
- [ ] Killing the app right after an edit leaves a valid file containing that edit.
- [ ] A second copy of the app cannot open the data.
- [ ] A corrupt file at launch stays untouched unless Start fresh is chosen. A newer-version file is never written.
- [ ] A failed save shows a banner and succeeds on a later retry.
- [ ] Window size and position survive a restart, and the window cannot shrink below 900 × 560.

* [ ] Code follows the module layout, and `cargo test` passes on all three systems.
* [ ] Undoing an `apply` with its returned inverse restores the store exactly, for every action.
* [ ] Over-long text is capped, and a multi-line paste makes one task.

### Phase 2: Arranging tasks

Add drag and drop, scroll indicators, notes and undo/redo.

- [ ] Dragging reorders within a cell and moves between cells, and the result survives a restart.
- [ ] A drop outside every cell changes nothing.
- [ ] With 30 tasks in one day, all are reachable, “N more” counts the hidden ones and dragging near an edge scrolls.
- [ ] A multi-line note saves and reloads unchanged, and Esc discards an edit to it.
- [ ] Deleting then undoing restores title, note, date and position.
- [ ] Redo reapplies the action, and a new action clears the redo stack.

### Phase 3: Navigation, input and settings

Add the calendar popup, Move to date, the input bar, Settings, shortcuts and custom themes.

- [ ] Clicking a calendar day shows its week. Hover only highlights, and days with incomplete tasks are in the notice color.
- [ ] Move to date sends a task to a day in another week or to Inbox, and one undo returns it.
- [ ] With week start set to Sunday, 30 Dec 2026 shows 27 Dec 2026 to 2 Jan 2027, and no task changes date.
- [ ] Enter in the input bar adds to the chosen target and Ctrl/Cmd+Enter to the other.
- [ ] Week start, input target and theme survive a restart.
- [ ] Every shortcut works, and single-key ones do nothing while typing.

* [ ] A task can be added, edited, completed, reordered, moved and deleted with the keyboard only.
* [ ] Both default themes match the visual spec: monospace text, dividers, no fills or rounded shapes.

- [ ] A new theme file appears in Settings, applies at once when picked and survives a restart.
- [ ] Editing that file updates colors on refocus, and a broken file falls back to Default with a banner.

### Phase 4: Rollover, sync folder and backups

Add the rollover banner, data folder choice, outside-change handling, and backups with their two settings.

- [ ] Move to Today or Inbox moves all overdue incomplete tasks, and one undo restores them.
- [ ] A dismissed banner stays hidden until the next day, even after a restart.
- [ ] Choosing an empty folder copies the data. Choosing one with data asks before using it.
- [ ] A missing data folder offers Retry or Choose folder and creates no empty file.
- [ ] An edit made to `data.json` elsewhere appears on refocus and is not overwritten.
- [ ] With default settings, after 10 days of use exactly 7 backups remain, and one restores correctly.

* [ ] A half-written `data.json` arriving while the app is open pauses saving, and the tasks return to normal once it is complete.

- [ ] Changing the backup interval or keep count takes effect at the next write and survives a restart.

### Phase 5: Shipping

Add the icon, logging, CI and installers.

- [ ] Each package installs and launches on a clean machine of its system.
- [ ] Logs rotate and contain no task text.
- [ ] CI passes on all three systems.

## On hold

- Recurring tasks and search.
