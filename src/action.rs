use crate::model::{Store, Task, normalize_note, normalize_title};
use chrono::NaiveDate;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Insert(Task),
    Delete(Uuid),
    Edit {
        id: Uuid,
        title: String,
        note: String,
    },
    SetCompleted {
        id: Uuid,
        completed: bool,
    },
    Move {
        id: Uuid,
        to: Option<NaiveDate>,
        position: u32,
    },
    Batch(Vec<Action>),
}

/// Apply an action to the store and return the action that undoes it.
///
/// Every mutation of tasks goes through this function so saving and undo share
/// one path. Applying the returned inverse restores the store exactly.
pub fn apply(store: &mut Store, action: Action) -> Action {
    match action {
        Action::Insert(mut task) => {
            let title = normalize_title(&task.title);
            if title.is_empty() {
                return Action::Batch(Vec::new());
            }
            task.title = title;
            task.note = normalize_note(&task.note);
            let target = task.assigned_date;
            let id = task.id;
            if store.find(id).is_some() {
                return Action::Batch(Vec::new());
            }
            let mut raw_ids: Vec<Uuid> = store
                .raw_tasks_in_cell(target)
                .iter()
                .map(|t| t.id)
                .collect();
            let insert_index = (task.position as usize).min(raw_ids.len());
            raw_ids.insert(insert_index, id);
            task.position = insert_index as u32;
            store.tasks.push(task);
            set_cell_positions(store, target, &raw_ids);
            Action::Delete(id)
        }
        Action::Delete(id) => {
            let Some(index) = store.tasks.iter().position(|task| task.id == id) else {
                return Action::Batch(Vec::new());
            };
            let raw_index = store.raw_index_of(id).unwrap_or(index);
            let cell = store.tasks[index].assigned_date;
            let mut removed = store.tasks.remove(index);
            removed.position = raw_index as u32;
            let remaining: Vec<Uuid> = store.raw_tasks_in_cell(cell).iter().map(|t| t.id).collect();
            set_cell_positions(store, cell, &remaining);
            Action::Insert(removed)
        }
        Action::Edit { id, title, note } => {
            let Some(task) = store.find_mut(id) else {
                return Action::Batch(Vec::new());
            };
            let old_title = task.title.clone();
            let old_note = task.note.clone();
            let new_title = normalize_title(&title);
            if !new_title.is_empty() {
                task.title = new_title;
            }
            task.note = normalize_note(&note);
            Action::Edit {
                id,
                title: old_title,
                note: old_note,
            }
        }
        Action::SetCompleted { id, completed } => {
            let Some(task) = store.find_mut(id) else {
                return Action::Batch(Vec::new());
            };
            let old = task.completed;
            task.completed = completed;
            Action::SetCompleted { id, completed: old }
        }
        Action::Move { id, to, position } => {
            let Some(index) = store.tasks.iter().position(|task| task.id == id) else {
                return Action::Batch(Vec::new());
            };
            let old_date = store.tasks[index].assigned_date;
            let old_raw_index = store.raw_index_of(id).unwrap_or(index);
            let mut moved = store.tasks.remove(index);
            if old_date != to {
                let remaining_source: Vec<Uuid> = store
                    .raw_tasks_in_cell(old_date)
                    .iter()
                    .map(|t| t.id)
                    .collect();
                set_cell_positions(store, old_date, &remaining_source);
            }
            let mut target_ids: Vec<Uuid> =
                store.raw_tasks_in_cell(to).iter().map(|t| t.id).collect();
            let insert_index = (position as usize).min(target_ids.len());
            target_ids.insert(insert_index, id);
            moved.assigned_date = to;
            moved.position = insert_index as u32;
            store.tasks.push(moved);
            set_cell_positions(store, to, &target_ids);
            Action::Move {
                id,
                to: old_date,
                position: old_raw_index as u32,
            }
        }
        Action::Batch(actions) => {
            let mut inverses = Vec::with_capacity(actions.len());
            for action in actions {
                inverses.push(apply(store, action));
            }
            inverses.reverse();
            Action::Batch(inverses)
        }
    }
}

fn set_cell_positions(store: &mut Store, cell: Option<NaiveDate>, ordered_ids: &[Uuid]) {
    for (position, id) in ordered_ids.iter().enumerate() {
        if let Some(task) = store.find_mut(*id) {
            task.position = position as u32;
        }
    }
    // Any task that belongs to the cell but was not listed keeps a valid order.
    let missing: Vec<Uuid> = store
        .raw_tasks_in_cell(cell)
        .iter()
        .filter(|task| !ordered_ids.contains(&task.id))
        .map(|task| task.id)
        .collect();
    if !missing.is_empty() {
        let mut all: Vec<Uuid> = ordered_ids.to_vec();
        all.extend(missing);
        for (position, id) in all.iter().enumerate() {
            if let Some(task) = store.find_mut(*id) {
                task.position = position as u32;
            }
        }
    }
}

/// The raw insertion index that puts a task at the end of its completed or
/// incomplete group in `to`, excluding `exclude` if it is being moved from
/// the same cell.
pub fn end_of_group_insert_index(
    store: &Store,
    to: Option<NaiveDate>,
    exclude: Option<Uuid>,
    completed: bool,
) -> u32 {
    let raw: Vec<&Task> = store
        .raw_tasks_in_cell(to)
        .into_iter()
        .filter(|task| Some(task.id) != exclude)
        .collect();
    let group_indices: Vec<usize> = raw
        .iter()
        .enumerate()
        .filter(|(_, task)| task.completed == completed)
        .map(|(index, _)| index)
        .collect();
    if let Some(&last) = group_indices.last() {
        (last + 1) as u32
    } else {
        raw.len() as u32
    }
}

/// Convert a desired index within a completed/incomplete group (in displayed
/// order) into the raw insertion index used by [`Action::Move`].
pub fn group_insert_index_to_raw(
    store: &Store,
    to: Option<NaiveDate>,
    exclude: Option<Uuid>,
    completed: bool,
    group_index: usize,
) -> u32 {
    let raw: Vec<&Task> = store
        .raw_tasks_in_cell(to)
        .into_iter()
        .filter(|task| Some(task.id) != exclude)
        .collect();
    let group_indices: Vec<usize> = raw
        .iter()
        .enumerate()
        .filter(|(_, task)| task.completed == completed)
        .map(|(index, _)| index)
        .collect();
    if group_index < group_indices.len() {
        group_indices[group_index] as u32
    } else if let Some(&last) = group_indices.last() {
        (last + 1) as u32
    } else {
        raw.len() as u32
    }
}

/// Build the action for moving a task to the end of its group in `to`.
pub fn move_task_to_end(store: &Store, id: Uuid, to: Option<NaiveDate>) -> Option<Action> {
    let task = store.find(id)?;
    let position = end_of_group_insert_index(store, to, Some(id), task.completed);
    Some(Action::Move { id, to, position })
}

/// Build a move action that reorders a task within its completed/incomplete
/// group by `delta` positions (negative is up).
pub fn move_within_group(store: &Store, id: Uuid, delta: i32) -> Option<Action> {
    let task = store.find(id)?;
    let cell = task.assigned_date;
    let group: Vec<Uuid> = store
        .raw_tasks_in_cell(cell)
        .into_iter()
        .filter(|candidate| candidate.completed == task.completed)
        .map(|candidate| candidate.id)
        .collect();
    let current = group.iter().position(|candidate| *candidate == id)?;
    let target = current as i32 + delta;
    if target < 0 || target >= group.len() as i32 {
        return None;
    }
    let raw = group_insert_index_to_raw(store, cell, Some(id), task.completed, target as usize);
    Some(Action::Move {
        id,
        to: cell,
        position: raw,
    })
}

/// Move every overdue incomplete task to `to` (Today or Inbox) in one batch.
/// Tasks are ordered by old date, then position.
pub fn rollover_action(store: &Store, today: NaiveDate, to: Option<NaiveDate>) -> Option<Action> {
    let mut overdue: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|task| {
            !task.completed && task.assigned_date.is_some_and(|assigned| assigned < today)
        })
        .collect();
    if overdue.is_empty() {
        return None;
    }
    overdue.sort_by(|a, b| {
        a.assigned_date
            .cmp(&b.assigned_date)
            .then_with(|| a.position.cmp(&b.position))
            .then_with(|| a.id.cmp(&b.id))
    });
    let mut simulated = store.clone();
    let mut actions = Vec::with_capacity(overdue.len());
    for task in overdue {
        let id = task.id;
        let position = end_of_group_insert_index(&simulated, to, Some(id), false);
        let action = Action::Move { id, to, position };
        apply(&mut simulated, action.clone());
        actions.push(action);
    }
    Some(Action::Batch(actions))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Store;
    use chrono::NaiveDate;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    fn task(title: &str, date: Option<NaiveDate>, position: u32) -> Task {
        Task::new(title, date, position)
    }

    fn store_with(tasks: Vec<Task>) -> Store {
        let mut store = Store { tasks };
        store.normalize_positions();
        store
    }

    fn roundtrip(store: &Store, action: Action) {
        let mut copy = store.clone();
        let inverse = apply(&mut copy, action);
        let mut restored = copy.clone();
        apply(&mut restored, inverse);
        assert_eq!(&restored, store);
    }

    #[test]
    fn insert_creates_normalized_positions_and_inverse_restores() {
        let store = store_with(vec![task("a", Some(d(30)), 0), task("b", Some(d(30)), 1)]);
        roundtrip(&store, Action::Insert(task("c", Some(d(30)), 2)));
        let mut copy = store.clone();
        apply(&mut copy, Action::Insert(task("c", Some(d(30)), 2)));
        let titles: Vec<&str> = copy
            .raw_tasks_in_cell(Some(d(30)))
            .iter()
            .map(|t| t.title.as_str())
            .collect();
        assert_eq!(titles, vec!["a", "b", "c"]);
        assert_eq!(copy.raw_tasks_in_cell(Some(d(30)))[2].position, 2);
    }

    #[test]
    fn blank_insert_is_discarded() {
        let store = store_with(vec![]);
        let mut copy = store.clone();
        let inverse = apply(&mut copy, Action::Insert(task("   ", None, 0)));
        assert_eq!(copy, store);
        apply(&mut copy, inverse);
        assert_eq!(copy, store);
    }

    #[test]
    fn delete_and_undo_restore_exact_store() {
        let store = store_with(vec![
            task("a", Some(d(30)), 0),
            task("b", Some(d(30)), 1),
            task("c", Some(d(31)), 0),
        ]);
        roundtrip(&store, Action::Delete(store.tasks[1].id));
    }

    #[test]
    fn edit_and_inverse_restore_title_and_note() {
        let mut store = store_with(vec![task("a", None, 0)]);
        store.tasks[0].note = "old".to_owned();
        let id = store.tasks[0].id;
        roundtrip(
            &store,
            Action::Edit {
                id,
                title: "new".to_owned(),
                note: "line1\nline2".to_owned(),
            },
        );
        let mut copy = store.clone();
        apply(
            &mut copy,
            Action::Edit {
                id,
                title: "   ".to_owned(),
                note: String::new(),
            },
        );
        assert_eq!(copy.find(id).unwrap().title, "a");
        assert!(copy.find(id).unwrap().note.is_empty());
    }

    #[test]
    fn complete_toggle_does_not_change_position_and_inverse_restores() {
        let store = store_with(vec![
            task("a", Some(d(30)), 0),
            task("b", Some(d(30)), 1),
            task("c", Some(d(30)), 2),
        ]);
        let b = store.tasks[1].id;
        let mut copy = store.clone();
        let inverse = apply(
            &mut copy,
            Action::SetCompleted {
                id: b,
                completed: true,
            },
        );
        assert_eq!(copy.find(b).unwrap().position, 1);
        let titles: Vec<&str> = copy
            .display_tasks_in_cell(Some(d(30)))
            .iter()
            .map(|t| t.title.as_str())
            .collect();
        assert_eq!(titles, vec!["a", "c", "b"]);
        roundtrip(
            &store,
            Action::SetCompleted {
                id: b,
                completed: true,
            },
        );
        apply(&mut copy, inverse);
        assert_eq!(copy, store);
    }

    #[test]
    fn move_between_cells_and_undo_restores_positions() {
        let store = store_with(vec![
            task("a", Some(d(30)), 0),
            task("b", Some(d(30)), 1),
            task("c", None, 0),
        ]);
        let a = store.tasks[0].id;
        roundtrip(
            &store,
            Action::Move {
                id: a,
                to: None,
                position: 0,
            },
        );
        let mut copy = store.clone();
        apply(
            &mut copy,
            Action::Move {
                id: a,
                to: None,
                position: 0,
            },
        );
        assert_eq!(copy.find(a).unwrap().assigned_date, None);
        assert_eq!(copy.find(a).unwrap().position, 0);
        assert_eq!(copy.raw_tasks_in_cell(Some(d(30))).len(), 1);
    }

    #[test]
    fn move_within_cell_and_undo_restores_exact_positions() {
        let store = store_with(vec![
            task("a", Some(d(30)), 0),
            task("b", Some(d(30)), 1),
            task("c", Some(d(30)), 2),
        ]);
        let c = store.tasks[2].id;
        roundtrip(
            &store,
            Action::Move {
                id: c,
                to: Some(d(30)),
                position: 0,
            },
        );
    }

    #[test]
    fn move_keeps_group_order_with_completed_tasks() {
        let mut store = store_with(vec![
            task("a", Some(d(30)), 0),
            task("b", Some(d(30)), 1),
            task("c", Some(d(30)), 2),
        ]);
        let b = store.tasks[1].id;
        apply(
            &mut store,
            Action::SetCompleted {
                id: b,
                completed: true,
            },
        );
        let target = store.tasks[2].id;
        let raw = group_insert_index_to_raw(&store, Some(d(30)), Some(target), false, 0);
        apply(
            &mut store,
            Action::Move {
                id: target,
                to: Some(d(30)),
                position: raw,
            },
        );
        let incomplete: Vec<&str> = store
            .display_tasks_in_cell(Some(d(30)))
            .into_iter()
            .filter(|t| !t.completed)
            .map(|t| t.title.as_str())
            .collect();
        assert_eq!(incomplete, vec!["c", "a"]);
    }

    #[test]
    fn batch_inverse_restores_every_action() {
        let store = store_with(vec![task("a", Some(d(30)), 0), task("b", Some(d(31)), 0)]);
        let actions = vec![
            Action::SetCompleted {
                id: store.tasks[0].id,
                completed: true,
            },
            Action::Edit {
                id: store.tasks[1].id,
                title: "changed".to_owned(),
                note: "note".to_owned(),
            },
            Action::Move {
                id: store.tasks[0].id,
                to: None,
                position: 0,
            },
        ];
        roundtrip(&store, Action::Batch(actions));
    }

    #[test]
    fn rollover_moves_only_overdue_incomplete_tasks_and_undo_restores() {
        let mut store = store_with(vec![
            task("old-a", Some(d(28)), 0),
            task("old-b", Some(d(28)), 1),
            task("old-c", Some(d(29)), 0),
            task("today", Some(d(30)), 0),
            task("done", Some(d(28)), 2),
        ]);
        store.tasks[4].completed = true;
        store.normalize_positions();
        let today = d(30);
        let action = rollover_action(&store, today, Some(today)).unwrap();
        let mut copy = store.clone();
        apply(&mut copy, action.clone());
        for task in copy.tasks.iter().filter(|t| !t.completed) {
            assert!(task.assigned_date.unwrap() >= today);
        }
        let today_titles: Vec<&str> = copy
            .display_tasks_in_cell(Some(today))
            .iter()
            .filter(|t| !t.completed)
            .map(|t| t.title.as_str())
            .collect();
        assert_eq!(today_titles, vec!["today", "old-a", "old-b", "old-c"]);
        assert!(copy.find(store.tasks[4].id).unwrap().completed);
        roundtrip(&store, action);
    }

    #[test]
    fn move_within_group_reorders_and_undo_restores() {
        let store = store_with(vec![
            task("a", Some(d(30)), 0),
            task("b", Some(d(30)), 1),
            task("c", Some(d(30)), 2),
        ]);
        let b = store.tasks[1].id;
        let up = move_within_group(&store, b, -1).unwrap();
        roundtrip(&store, up.clone());
        let mut copy = store.clone();
        apply(&mut copy, up);
        let titles: Vec<&str> = copy
            .display_tasks_in_cell(Some(d(30)))
            .iter()
            .map(|t| t.title.as_str())
            .collect();
        assert_eq!(titles, vec!["b", "a", "c"]);
    }
}
