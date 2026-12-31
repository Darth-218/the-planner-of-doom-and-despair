use chrono::{NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MIN_GRID_MARGIN: u32 = 0;
pub const MAX_GRID_MARGIN: u32 = 80;
pub const GRID_MARGIN_STEP: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputTarget {
    Inbox,
    Today,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    Default,
    DefaultLight,
    DefaultDark,
    Custom(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupInterval {
    OneHour,
    SixHours,
    OneDay,
    SevenDays,
}

impl BackupInterval {
    pub const ALL: [BackupInterval; 4] = [
        BackupInterval::OneHour,
        BackupInterval::SixHours,
        BackupInterval::OneDay,
        BackupInterval::SevenDays,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BackupInterval::OneHour => "1 hour",
            BackupInterval::SixHours => "6 hours",
            BackupInterval::OneDay => "1 day",
            BackupInterval::SevenDays => "7 days",
        }
    }

    pub fn hours(self) -> Option<i64> {
        match self {
            BackupInterval::OneHour => Some(1),
            BackupInterval::SixHours => Some(6),
            BackupInterval::OneDay | BackupInterval::SevenDays => None,
        }
    }

    pub fn days(self) -> Option<i64> {
        match self {
            BackupInterval::OneDay => Some(1),
            BackupInterval::SevenDays => Some(7),
            BackupInterval::OneHour | BackupInterval::SixHours => None,
        }
    }
}

mod weekday_serde {
    use chrono::Weekday;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(weekday: &Weekday, serializer: S) -> Result<S::Ok, S::Error> {
        let value = weekday.num_days_from_monday() as u8;
        serializer.serialize_u8(value)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Weekday, D::Error> {
        let value = u8::deserialize(deserializer)?;
        Ok(match value % 7 {
            0 => Weekday::Mon,
            1 => Weekday::Tue,
            2 => Weekday::Wed,
            3 => Weekday::Thu,
            4 => Weekday::Fri,
            5 => Weekday::Sat,
            _ => Weekday::Sun,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(with = "weekday_serde")]
    pub week_start: Weekday,
    pub input_target: InputTarget,
    pub theme: ThemeChoice,
    pub data_folder: Option<PathBuf>,
    pub backup_interval: BackupInterval,
    pub backups_to_keep: u32,
    pub grid_margin_horizontal: u32,
    pub grid_margin_vertical: u32,
    pub rollover_dismissed: Option<NaiveDate>,
    #[serde(default)]
    pub initialized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            week_start: Weekday::Mon,
            input_target: InputTarget::Inbox,
            theme: ThemeChoice::Default,
            data_folder: None,
            backup_interval: BackupInterval::OneDay,
            backups_to_keep: 7,
            grid_margin_horizontal: 12,
            grid_margin_vertical: 24,
            rollover_dismissed: None,
            initialized: false,
        }
    }
}

impl Settings {
    pub fn sanitize(&mut self) {
        self.backups_to_keep = self.backups_to_keep.clamp(1, 100);
        self.grid_margin_horizontal = self
            .grid_margin_horizontal
            .clamp(MIN_GRID_MARGIN, MAX_GRID_MARGIN);
        self.grid_margin_vertical = self
            .grid_margin_vertical
            .clamp(MIN_GRID_MARGIN, MAX_GRID_MARGIN);
    }

    pub fn load(storage: Option<&dyn eframe::Storage>) -> Self {
        let Some(storage) = storage else {
            return Self::default();
        };
        let Some(raw) = storage.get_string(SETTINGS_KEY) else {
            return Self::default();
        };
        match serde_json::from_str::<Settings>(&raw) {
            Ok(mut settings) => {
                settings.sanitize();
                settings
            }
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        if let Ok(raw) = serde_json::to_string(self) {
            storage.set_string(SETTINGS_KEY, raw);
        }
    }
}

pub const SETTINGS_KEY: &str = "planner_settings_v1";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_design() {
        let settings = Settings::default();
        assert_eq!(settings.week_start, Weekday::Mon);
        assert_eq!(settings.input_target, InputTarget::Inbox);
        assert_eq!(settings.theme, ThemeChoice::Default);
        assert_eq!(settings.backup_interval, BackupInterval::OneDay);
        assert_eq!(settings.backups_to_keep, 7);
        assert_eq!(settings.grid_margin_horizontal, 12);
        assert_eq!(settings.grid_margin_vertical, 24);
        assert_eq!(settings.rollover_dismissed, None);
    }

    #[test]
    fn clamps_backups_to_keep() {
        let mut settings = Settings {
            backups_to_keep: 500,
            ..Settings::default()
        };
        settings.sanitize();
        assert_eq!(settings.backups_to_keep, 100);
        settings.backups_to_keep = 0;
        settings.sanitize();
        assert_eq!(settings.backups_to_keep, 1);
        settings.grid_margin_horizontal = 500;
        settings.grid_margin_vertical = 500;
        settings.sanitize();
        assert_eq!(settings.grid_margin_horizontal, MAX_GRID_MARGIN);
        assert_eq!(settings.grid_margin_vertical, MAX_GRID_MARGIN);
    }

    #[test]
    fn roundtrips_json() {
        let settings = Settings {
            week_start: Weekday::Sun,
            input_target: InputTarget::Today,
            theme: ThemeChoice::Custom("amber.toml".to_owned()),
            data_folder: Some(PathBuf::from("/tmp/planner")),
            backup_interval: BackupInterval::SixHours,
            backups_to_keep: 12,
            grid_margin_horizontal: 20,
            grid_margin_vertical: 32,
            rollover_dismissed: Some(NaiveDate::from_ymd_opt(2026, 12, 30).unwrap()),
            initialized: true,
        };
        let raw = serde_json::to_string(&settings).unwrap();
        let parsed: Settings = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed, settings);
    }
}
