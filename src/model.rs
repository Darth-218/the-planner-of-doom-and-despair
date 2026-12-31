use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

pub const MAX_TITLE_CHARS: usize = 500;
pub const MAX_NOTE_CHARS: usize = 10_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: Uuid,
    pub title: String,
    pub note: String,
    pub completed: bool,
    pub assigned_date: Option<NaiveDate>,
    pub position: u32,
}

impl Task {
    pub fn new(title: &str, assigned_date: Option<NaiveDate>, position: u32) -> Self {
        Self {
            id: Uuid::new_v4(),
            title: normalize_title(title),
            note: String::new(),
            completed: false,
            assigned_date,
            position,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Store {
    pub tasks: Vec<Task>,
}

impl PartialEq for Store {
    fn eq(&self, other: &Self) -> bool {
        if self.tasks.len() != other.tasks.len() {
            return false;
        }
        let mut left: Vec<&Task> = self.tasks.iter().collect();
        let mut right: Vec<&Task> = other.tasks.iter().collect();
        left.sort_by_key(|task| task.id);
        right.sort_by_key(|task| task.id);
        left == right
    }
}

impl Eq for Store {}

impl Store {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn find(&self, id: Uuid) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }

    pub fn find_mut(&mut self, id: Uuid) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|task| task.id == id)
    }

    /// Tasks in a cell ordered by position, then id (the raw storage order).
    pub fn raw_tasks_in_cell(&self, date: Option<NaiveDate>) -> Vec<&Task> {
        let mut tasks: Vec<&Task> = self
            .tasks
            .iter()
            .filter(|task| task.assigned_date == date)
            .collect();
        tasks.sort_by(|a, b| a.position.cmp(&b.position).then_with(|| a.id.cmp(&b.id)));
        tasks
    }

    /// Tasks in a cell as displayed: incomplete first, then completed, each by
    /// position and id.
    pub fn display_tasks_in_cell(&self, date: Option<NaiveDate>) -> Vec<&Task> {
        let mut tasks = self.raw_tasks_in_cell(date);
        tasks.sort_by(|a, b| {
            a.completed
                .cmp(&b.completed)
                .then_with(|| a.position.cmp(&b.position))
                .then_with(|| a.id.cmp(&b.id))
        });
        tasks
    }

    pub fn cell_keys(&self) -> HashSet<Option<NaiveDate>> {
        self.tasks.iter().map(|task| task.assigned_date).collect()
    }

    /// Renumber all cells so positions are contiguous `0..n-1`, preserving the
    /// order given by position, then id. Also repairs gaps and ties on load.
    pub fn normalize_positions(&mut self) {
        self.renumber_cell_keys(self.cell_keys());
    }

    pub fn renumber_cell_keys(&mut self, keys: HashSet<Option<NaiveDate>>) {
        for key in keys {
            let mut indices: Vec<usize> = self
                .tasks
                .iter()
                .enumerate()
                .filter(|(_, task)| task.assigned_date == key)
                .map(|(index, _)| index)
                .collect();
            indices.sort_by(|&a, &b| {
                self.tasks[a]
                    .position
                    .cmp(&self.tasks[b].position)
                    .then_with(|| self.tasks[a].id.cmp(&self.tasks[b].id))
            });
            for (position, index) in indices.into_iter().enumerate() {
                self.tasks[index].position = position as u32;
            }
        }
    }

    pub fn next_position_in_cell(&self, date: Option<NaiveDate>) -> u32 {
        let count = self
            .tasks
            .iter()
            .filter(|task| task.assigned_date == date)
            .count();
        count as u32
    }

    pub fn raw_index_of(&self, id: Uuid) -> Option<usize> {
        let task = self.find(id)?;
        self.raw_tasks_in_cell(task.assigned_date)
            .iter()
            .position(|candidate| candidate.id == id)
    }
}

/// Normalize a title for storage or comparison: line breaks become spaces,
/// surrounding whitespace is trimmed, and text is capped at 500 characters.
pub fn normalize_title(raw: &str) -> String {
    let mut replaced = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            replaced.push(' ');
        } else if ch == '\n' {
            replaced.push(' ');
        } else {
            replaced.push(ch);
        }
    }
    let trimmed = replaced.trim();
    let capped: String = trimmed.chars().take(MAX_TITLE_CHARS).collect();
    capped.trim_end().to_string()
}

/// Sanitize a title while the user is typing, without trimming the ends.
pub fn sanitize_title_input(raw: &str) -> String {
    let mut replaced = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    let mut count = 0;
    while let Some(ch) = chars.next() {
        let mapped = if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            ' '
        } else if ch == '\n' {
            ' '
        } else {
            ch
        };
        if count >= MAX_TITLE_CHARS {
            break;
        }
        replaced.push(mapped);
        count += 1;
    }
    replaced.trim_end_matches('\r').to_string()
}

pub fn normalize_note(raw: &str) -> String {
    raw.chars().take(MAX_NOTE_CHARS).collect()
}

pub fn validate_task(task: &Task) -> Result<(), String> {
    if task.title.trim().is_empty() {
        return Err("task has an empty title".to_owned());
    }
    if task.title != task.title.trim() {
        return Err("task title is not trimmed".to_owned());
    }
    if task.title.chars().count() > MAX_TITLE_CHARS {
        return Err("task title is too long".to_owned());
    }
    if task.title.contains(['\n', '\r']) {
        return Err("task title contains a line break".to_owned());
    }
    if task.note.chars().count() > MAX_NOTE_CHARS {
        return Err("task note is too long".to_owned());
    }
    Ok(())
}

pub fn validate_store(store: &Store) -> Result<(), String> {
    let mut ids = HashSet::new();
    for task in &store.tasks {
        if !ids.insert(task.id) {
            return Err(format!("duplicate task id {}", task.id));
        }
        validate_task(task)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    #[test]
    fn orders_incomplete_first_then_completed_by_position() {
        let mut store = Store::new();
        let mut a = Task::new("a", Some(date(30)), 0);
        let b = Task::new("b", Some(date(30)), 1);
        let c = Task::new("c", Some(date(30)), 2);
        a.completed = false;
        // Complete the middle task without changing its position.
        let mut b_completed = b.clone();
        b_completed.completed = true;
        store.tasks = vec![a.clone(), b_completed, c.clone()];
        let titles: Vec<&str> = store
            .display_tasks_in_cell(Some(date(30)))
            .iter()
            .map(|t| t.title.as_str())
            .collect();
        assert_eq!(titles, vec!["a", "c", "b"]);
        // Reopening returns it to its former place.
        store.tasks[1].completed = false;
        let titles: Vec<&str> = store
            .display_tasks_in_cell(Some(date(30)))
            .iter()
            .map(|t| t.title.as_str())
            .collect();
        assert_eq!(titles, vec!["a", "b", "c"]);
    }

    #[test]
    fn normalizes_titles_and_line_breaks() {
        assert_eq!(
            normalize_title("  hello\nworld\r\nagain  "),
            "hello world again"
        );
        assert_eq!(normalize_title("   \n  "), "");
        let long = "x".repeat(600);
        assert_eq!(normalize_title(&long).chars().count(), MAX_TITLE_CHARS);
        assert_eq!(sanitize_title_input("a\nb").as_str(), "a b");
    }

    #[test]
    fn caps_notes() {
        let long = "n".repeat(20_000);
        assert_eq!(normalize_note(&long).chars().count(), MAX_NOTE_CHARS);
    }

    #[test]
    fn repairs_position_gaps_and_ties() {
        let mut store = Store::new();
        store.tasks = vec![
            Task::new("a", Some(date(30)), 5),
            Task::new("b", Some(date(30)), 5),
            Task::new("c", None, 9),
        ];
        store.normalize_positions();
        let raw = store.raw_tasks_in_cell(Some(date(30)));
        assert_eq!(raw[0].position, 0);
        assert_eq!(raw[1].position, 1);
        assert_eq!(store.raw_tasks_in_cell(None)[0].position, 0);
    }

    #[test]
    fn validates_duplicate_ids() {
        let task = Task::new("a", None, 0);
        let store = Store {
            tasks: vec![task.clone(), task],
        };
        assert!(validate_store(&store).is_err());
    }
}
