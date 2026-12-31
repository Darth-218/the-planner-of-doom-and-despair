use eframe::egui::{self, Color32, Rect, Ui};

use crate::settings::InputTarget;
use crate::ui::{PausedView, UiEvent, UiState, View, font, label_button, line_height};

#[derive(Clone, Copy)]
enum BAction {
    Overwrite,
    DismissPaused,
    DismissError,
    DismissTheme,
    DismissReplay,
    DismissInput,
    MoveRollover(InputTarget),
    DismissRollover,
}

struct Banner {
    text: String,
    color: Color32,
    actions: Vec<(&'static str, BAction, Color32)>,
}

pub fn show_banners(
    ui: &mut Ui,
    area: Rect,
    _state: &mut UiState,
    view: &View,
    events: &mut Vec<UiEvent>,
) -> f32 {
    let colors = view.colors;
    let lh = line_height(ui);
    let mut banners: Vec<Banner> = Vec::new();
    if let Some(msg) = &view.banners.failed_save {
        banners.push(Banner {
            text: format!("Could not save data: {msg}"),
            color: colors.danger,
            actions: Vec::new(),
        });
    }
    if !view.banners.paused_dismissed
        && let Some(paused) = &view.banners.paused
    {
        match paused {
                PausedView::Unreadable => banners.push(Banner {
                    text: "The data file changed and cannot be read. Saving is paused.".to_owned(),
                    color: colors.danger,
                    actions: vec![
                        ("Overwrite with my copy", BAction::Overwrite, colors.danger),
                        ("Dismiss", BAction::DismissPaused, colors.muted),
                    ],
                }),
                PausedView::NewerVersion(v) => banners.push(Banner {
                    text: format!(
                        "The data file was written by a newer version (version {v}). Update the app to open it; saving is paused."
                    ),
                    color: colors.danger,
                    actions: vec![("Dismiss", BAction::DismissPaused, colors.muted)],
                }),
            }
    }
    if let Some(msg) = &view.banners.theme_error {
        banners.push(Banner {
            text: msg.clone(),
            color: colors.danger,
            actions: vec![("Dismiss", BAction::DismissTheme, colors.muted)],
        });
    }
    if let Some(msg) = &view.banners.error_message {
        banners.push(Banner {
            text: msg.clone(),
            color: colors.danger,
            actions: vec![("Dismiss", BAction::DismissError, colors.muted)],
        });
    }
    if let Some(msg) = &view.banners.replay_notice {
        banners.push(Banner {
            text: msg.clone(),
            color: colors.danger,
            actions: vec![("Dismiss", BAction::DismissReplay, colors.muted)],
        });
    }
    if let Some(msg) = &view.banners.input_notice {
        banners.push(Banner {
            text: msg.clone(),
            color: colors.notice,
            actions: vec![("Dismiss", BAction::DismissInput, colors.muted)],
        });
    }
    if view.banners.rollover_count > 0 {
        let text = if view.banners.rollover_count == 1 {
            "1 unfinished task from earlier days".to_owned()
        } else {
            format!(
                "{} unfinished tasks from earlier days",
                view.banners.rollover_count
            )
        };
        banners.push(Banner {
            text,
            color: colors.notice,
            actions: vec![
                (
                    "Move to Today",
                    BAction::MoveRollover(InputTarget::Today),
                    colors.notice,
                ),
                (
                    "Move to Inbox",
                    BAction::MoveRollover(InputTarget::Inbox),
                    colors.notice,
                ),
                ("Dismiss", BAction::DismissRollover, colors.notice),
            ],
        });
    }
    if banners.is_empty() {
        return 0.0;
    }

    let left = area.left();
    let right = area.right();
    let width = area.width();
    let mut y = area.top();
    for banner in banners {
        let action_widths: Vec<f32> = banner
            .actions
            .iter()
            .map(|(label, _, _)| {
                ui.painter()
                    .layout_no_wrap((*label).to_owned(), font(), Color32::WHITE)
                    .size()
                    .x
            })
            .collect();
        let actions_total: f32 = action_widths.iter().sum::<f32>()
            + 16.0 * banner.actions.len().saturating_sub(1) as f32;
        let has_actions = !banner.actions.is_empty();
        let text_width = if has_actions {
            (width - actions_total - 16.0).max(80.0)
        } else {
            width
        };
        let galley = ui
            .painter()
            .layout(banner.text.clone(), font(), banner.color, text_width);
        let row_h = galley.size().y.max(lh);
        let text_pos = egui::pos2(left, y);
        ui.painter().galley(text_pos, galley, banner.color);
        if has_actions {
            let mut x = right - actions_total;
            for (i, (label, action, color)) in banner.actions.iter().enumerate() {
                let resp = label_button(
                    ui,
                    egui::pos2(x, y),
                    ("banner_action", y.to_bits(), i, *label),
                    label,
                    *color,
                    colors.selected,
                );
                if resp.clicked() {
                    match action {
                        BAction::Overwrite => events.push(UiEvent::OverwriteBadFile),
                        BAction::DismissPaused => events.push(UiEvent::DismissPaused),
                        BAction::DismissError => events.push(UiEvent::DismissError),
                        BAction::DismissTheme => events.push(UiEvent::DismissThemeError),
                        BAction::DismissReplay => events.push(UiEvent::DismissReplayNotice),
                        BAction::DismissInput => events.push(UiEvent::DismissInputNotice),
                        BAction::MoveRollover(t) => events.push(UiEvent::MoveRollover(*t)),
                        BAction::DismissRollover => events.push(UiEvent::DismissRollover),
                    }
                }
                x += action_widths[i] + 16.0;
            }
        }
        y += row_h + 6.0;
    }
    y - area.top()
}
