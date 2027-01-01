# The planner of doom and despair

A local-first weekly planner desktop app for Windows, macOS, and Linux. It has a single 4×2 grid of days plus an Inbox, no accounts, and no syncing. Everything is stored in a plain JSON file in a folder you choose.

## Download

Prebuilt releases are published on the GitHub Releases page:

**https://github.com/Darth-218/the-planner-of-doom-and-despair/releases**

Pick the package for your system:

- **Windows:** download the `.exe` installer and run it.
- **macOS:** prebuilt builds are temporarily on hold; build from source below for now.
- **Linux:** download the `.AppImage`, make it executable, and run it:

  ```bash
  chmod +x ./<downloaded-file>.AppImage
  ./<downloaded-file>.AppImage
  ```

  If FUSE is unavailable, run it with:

  ```bash
  ./<downloaded-file>.AppImage --appimage-extract-and-run
  ```

The v1 builds are unsigned, so Windows SmartScreen and macOS Gatekeeper will warn on first launch. On macOS, right-click the app and choose **Open**, or allow it from **System Settings → Privacy & Security**.

If no release is available yet, run or build from source below.

## Run from source

Requirements: Rust 1.95+ and Cargo.

```bash
git clone https://github.com/Darth-218/the-planner-of-doom-and-despair.git
cd the-planner-of-doom-and-despair
cargo run --release
```

On NixOS, a development shell with the needed libraries is included:

```bash
nix-shell --run 'cargo run --release'
```

To cross-compile a standalone Windows executable from Linux/NixOS, use the GNU target (the MSVC target cannot be cross-linked from Linux):

```bash
nix-shell --run 'rustup default stable && rustup target add x86_64-pc-windows-gnu'
nix-shell --run 'cargo build --release --target x86_64-pc-windows-gnu'
```

The result is `target/x86_64-pc-windows-gnu/release/weekly-planner.exe`. The release workflow builds the Windows installer natively on Windows.

Useful checks:

```bash
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

## Using the app

On first launch you get an empty grid with the input bar focused. The app saves automatically after every change.

### Layout and navigation

- The grid has four day cells on top and three days plus **Inbox** on the bottom.
- Weeks start on Monday by default; change this in **Settings**.
- The header controls are centered: `<` and `>` change weeks, the range shows the current week, **Today** jumps to this week, plus **Calendar** and **Settings**.
- Each day cell scrolls independently. `↑ N more` and `↓ N more` show hidden tasks.
- Tasks in **Inbox** have no date and appear every week.

### Adding tasks

- Use the input bar under the header. Type a title and press **Enter**.
- By default it adds to **Inbox**, or **Today** if you change it in Settings. **Ctrl/Cmd+Enter** adds to the other configured target.
- Select a day cell first and the input bar targets that day instead. The placeholder shows where the task will go.
- **Ctrl/Cmd+N** focuses the input bar.
- You can also add directly in a cell using its `>` row. **Enter** saves and keeps the row open; **Esc** cancels.

### Working with tasks

- **Complete/reopen:** click the `[ ]` / `[x]` checkbox or select the task and press **Space**.
- **Edit title:** click the task text, then **Enter** or click away to save; **Esc** cancels.
- **Edit note:** click the `*` after the title or press **N**. **Enter** adds a new line; **Ctrl/Cmd+Enter**, focus loss, or clicking away saves; **Esc** cancels.
- **Delete:** hover a task and click `×`.
- **Reorder:** drag a task within a cell or onto another cell.
- **Move to a date:** right-click a task and choose **Move to date…**, or select it and press **M**.
- **Move with number keys:** `1`–`7` move to Day 1–7 of the viewed week, `0` moves to Inbox.
- **Undo/redo:** **Ctrl/Cmd+Z** and **Ctrl/Cmd+Shift+Z**.

### Rollover banner

If incomplete tasks are dated before today, a banner offers **Move to Today**, **Move to Inbox**, and **Dismiss**. Overdue tasks move only through this banner. Dismissing hides it until the next day.

### Calendar

Open the calendar with the header button or **Ctrl/Cmd+G**. Hovering a day highlights its week, clicking jumps to that week, and **Esc** or clicking outside closes it without changing the week. Days with incomplete tasks use the notice color.

### Settings

The Settings window includes:

- Week start day
- Input bar target
- Theme (choose a built-in theme, or create and edit your own)
- Data folder
- Backup interval and number of backups to keep
- Grid horizontal and vertical margins (0–80 px in 4 px steps)

Changes apply immediately and are remembered on the next launch.

## Keyboard shortcuts

| Key | Action |
| --- | --- |
| Ctrl/Cmd+N | Focus input bar (targets selected day if one is selected) |
| Ctrl/Cmd+G | Open calendar |
| Left / Right | Previous / next week |
| T | Jump to this week |
| Tab / Shift+Tab | Select next / previous cell |
| Up / Down | Select previous / next task in the cell |
| A | Add a task in the selected cell |
| Enter | Edit title |
| N | Edit note |
| Space | Complete or reopen |
| Delete / Backspace | Delete selected task |
| Alt+Up / Alt+Down | Reorder within the completed or incomplete group |
| 1–7 | Move selected task to Day 1–7 |
| 0 | Move selected task to Inbox |
| M | Move selected task to a date |
| Ctrl/Cmd+Z / Ctrl/Cmd+Shift+Z | Undo / redo |
| Esc | Close popup, cancel drag, leave field, or clear selection |

Single-key shortcuts do nothing while a text field has focus.

## Data, backups, and themes

- Tasks are stored in `data.json` inside the configured data folder. The current path is shown in **Settings → Data folder**.
- The local app folder contains the lock file, `backups/`, `themes/`, and `logs/`.
- Backups are created automatically according to **Back up every** and pruned to **Backups to keep**. Files are named `backups/data-YYYY-MM-DD-HHMMSS.json`.
- To restore a backup, quit the app and copy the chosen backup over `data.json`.
- Custom themes are TOML files in the local app folder's `themes/` directory. Create or edit them from **Settings → Appearance → New theme… / Edit theme…**; the file is saved in that folder like any hand-written theme. An `example.toml` is created on first run. You can also edit a `.toml` file by hand and refocus the window to reload it; a broken theme falls back to Default with a banner.
- If saving is paused because the open file became unreadable or was written by a newer version, the app keeps your changes in memory. On quit while paused, unsaved work is written to `backups/unsaved-<timestamp>.json` with its path shown.
- Only one copy of the app can use the data at a time on the same computer.

## Development docs

The full specification and acceptance checklist are in [design-doc.md](design-doc.md).
