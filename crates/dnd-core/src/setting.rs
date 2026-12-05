//! Campaign settings: the world several campaigns can share.
//!
//! A setting is a folder under `campaigns/` (see `docs/SETTINGS_FORMAT.md`):
//!
//! ```text
//! campaigns/ashen-reach/
//!   setting.toml     name, terms, calendar
//!   entities.toml    NPCs, places, factions
//!   timeline.toml    history, secrets, sessions, planned events
//!   maps/*.toml      world maps (the image sits beside them)
//! ```
//!
//! A campaign names its setting (`Campaign::setting`) and keeps its own date,
//! so two campaigns in one world can sit at different points of its timeline.

use serde::{Deserialize, Serialize};

/// A world, with its calendar and history.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Setting {
    #[serde(default = "one")]
    pub format_version: u32,
    /// The folder name; not stored in the file.
    #[serde(skip)]
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default)]
    pub terms: Terms,
    #[serde(default)]
    pub calendar: Calendar,
    /// `entities.toml`
    #[serde(skip)]
    pub entities: Vec<Entity>,
    /// `timeline.toml`
    #[serde(skip)]
    pub timeline: Vec<TimelineEvent>,
    /// `maps/<id>.toml`
    #[serde(skip)]
    pub maps: Vec<SettingMap>,
}

fn one() -> u32 {
    1
}

impl Default for Setting {
    fn default() -> Self {
        Self {
            format_version: 1,
            id: String::new(),
            name: String::new(),
            description: String::new(),
            terms: Terms::default(),
            calendar: Calendar::default(),
            entities: Vec::new(),
            timeline: Vec::new(),
            maps: Vec::new(),
        }
    }
}

impl Setting {
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        Self { id: crate::Character::slug(&name), name, ..Default::default() }
    }

    pub fn entity(&self, id: &str) -> Option<&Entity> {
        self.entities.iter().find(|e| e.id == id)
    }
}

/// The setting's own words for common things.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Terms {
    pub session: String,
    pub arc: String,
    pub region: String,
    pub currency: String,
    pub faction: String,
}

impl Default for Terms {
    fn default() -> Self {
        Self { session: "Session".into(), arc: "Arc".into(), region: "Region".into(), currency: "gold".into(), faction: "Faction".into() }
    }
}

/// Weeks, months and eras. Years are numbered absolutely (…, -1, 0, 1, 2, …);
/// eras only change how a year is written.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Calendar {
    pub weekdays: Vec<String>,
    /// The weekday of the first day of year 1. Empty: the first weekday.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub epoch_weekday: String,
    /// Whether festival days take a place in the week. Usually they stand
    /// outside it and have no weekday.
    pub festivals_in_week: bool,
    pub months: Vec<Month>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub eras: Vec<Era>,
    /// `{weekday}`, `{day}`, `{month}`, `{year}`, `{era}` (abbreviation) and
    /// `{era_name}` are filled in.
    pub date_format: String,
}

impl Default for Calendar {
    /// A plain twelve-month calendar for a new setting to rename.
    fn default() -> Self {
        let months = [
            ("January", 31),
            ("February", 28),
            ("March", 31),
            ("April", 30),
            ("May", 31),
            ("June", 30),
            ("July", 31),
            ("August", 31),
            ("September", 30),
            ("October", 31),
            ("November", 30),
            ("December", 31),
        ];
        Self {
            weekdays: ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"].iter().map(|s| s.to_string()).collect(),
            epoch_weekday: String::new(),
            festivals_in_week: false,
            months: months.iter().map(|(n, d)| Month { id: crate::Character::slug(n), name: n.to_string(), days: *d, festival: false }).collect(),
            eras: Vec::new(),
            date_format: "{weekday}, {day} {month} {year}".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Month {
    /// What dates refer to; stays the same when the month is renamed.
    pub id: String,
    pub name: String,
    pub days: u32,
    /// A festival "month" of a day or a few, usually outside the week.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub festival: bool,
}

/// A way of writing years. An era that counts backward (like "BC") ends at
/// `ends_year` and numbers years down from it: `ends_year` is year 1 of it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Era {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub abbr: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_year: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_year: Option<i64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub counts_backward: bool,
}

/// A day in a setting's calendar. `month` is a month id.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct GameDate {
    pub year: i64,
    pub month: String,
    pub day: u32,
}

impl Calendar {
    pub fn year_length(&self) -> i64 {
        self.months.iter().map(|m| m.days.max(1) as i64).sum::<i64>().max(1)
    }

    fn month_index(&self, id: &str) -> Option<usize> {
        self.months.iter().position(|m| m.id == id)
    }

    pub fn month(&self, id: &str) -> Option<&Month> {
        self.months.iter().find(|m| m.id == id)
    }

    /// The first day of `year`.
    pub fn first_day(&self, year: i64) -> GameDate {
        GameDate { year, month: self.months.first().map(|m| m.id.clone()).unwrap_or_default(), day: 1 }
    }

    /// The same date moved onto a month and day this calendar has (after a
    /// month is removed or shortened).
    pub fn normalize(&self, d: &GameDate) -> GameDate {
        let Some(i) = self.month_index(&d.month).or(if self.months.is_empty() { None } else { Some(0) }) else {
            return GameDate { year: d.year, month: String::new(), day: d.day.max(1) };
        };
        let m = &self.months[i];
        GameDate { year: d.year, month: m.id.clone(), day: d.day.clamp(1, m.days.max(1)) }
    }

    /// Days since the first day of year 1 (negative before it).
    pub fn ordinal(&self, d: &GameDate) -> i64 {
        let d = self.normalize(d);
        let i = self.month_index(&d.month).unwrap_or(0);
        let before: i64 = self.months[..i.min(self.months.len())].iter().map(|m| m.days.max(1) as i64).sum();
        (d.year - 1) * self.year_length() + before + d.day as i64 - 1
    }

    pub fn from_ordinal(&self, n: i64) -> GameDate {
        let len = self.year_length();
        let year = n.div_euclid(len) + 1;
        let mut rest = n.rem_euclid(len);
        for m in &self.months {
            let days = m.days.max(1) as i64;
            if rest < days {
                return GameDate { year, month: m.id.clone(), day: rest as u32 + 1 };
            }
            rest -= days;
        }
        self.first_day(year)
    }

    pub fn add_days(&self, d: &GameDate, n: i64) -> GameDate {
        self.from_ordinal(self.ordinal(d) + n)
    }

    /// The same day of the next (or previous) month, cut to that month's
    /// length.
    pub fn add_months(&self, d: &GameDate, n: i64) -> GameDate {
        let count = self.months.len() as i64;
        if count == 0 {
            return d.clone();
        }
        let d = self.normalize(d);
        let i = self.month_index(&d.month).unwrap_or(0) as i64 + n;
        let year = d.year + i.div_euclid(count);
        let m = &self.months[i.rem_euclid(count) as usize];
        GameDate { year, month: m.id.clone(), day: d.day.min(m.days.max(1)) }
    }

    /// Days between `a` and `b` (positive when `b` is later).
    pub fn days_between(&self, a: &GameDate, b: &GameDate) -> i64 {
        self.ordinal(b) - self.ordinal(a)
    }

    /// The weekday, or None on a festival day that stands outside the week.
    pub fn weekday(&self, d: &GameDate) -> Option<&str> {
        let n = self.weekdays.len() as i64;
        if n == 0 {
            return None;
        }
        let d = self.normalize(d);
        let i = self.month_index(&d.month)?;
        if self.months[i].festival && !self.festivals_in_week {
            return None;
        }
        let in_week = |m: &Month| !m.festival || self.festivals_in_week;
        let week_year: i64 = self.months.iter().filter(|m| in_week(m)).map(|m| m.days.max(1) as i64).sum();
        let before: i64 = self.months[..i].iter().filter(|m| in_week(m)).map(|m| m.days.max(1) as i64).sum();
        let count = (d.year - 1) * week_year + before + d.day as i64 - 1;
        let epoch = self.weekdays.iter().position(|w| *w == self.epoch_weekday).unwrap_or(0) as i64;
        Some(&self.weekdays[(epoch + count).rem_euclid(n) as usize])
    }

    /// The era a year falls in, and the year as that era writes it.
    pub fn era_year(&self, year: i64) -> (Option<&Era>, i64) {
        for e in &self.eras {
            let after_start = e.starts_year.map(|s| year >= s).unwrap_or(true);
            let before_end = e.ends_year.map(|t| year <= t).unwrap_or(true);
            if after_start && before_end {
                let shown = if e.counts_backward {
                    e.ends_year.unwrap_or(0) - year + 1
                } else {
                    year - e.starts_year.unwrap_or(1) + 1
                };
                return (Some(e), shown);
            }
        }
        (None, year)
    }

    /// The date written in `date_format`.
    pub fn format(&self, d: &GameDate) -> String {
        let d = self.normalize(d);
        let (era, year) = self.era_year(d.year);
        let month = self.month(&d.month).map(|m| m.name.clone()).unwrap_or_else(|| d.month.clone());
        let weekday = self.weekday(&d).unwrap_or("").to_string();
        let fmt = if self.date_format.trim().is_empty() { "{day} {month} {year}" } else { &self.date_format };
        let mut out = fmt
            .replace("{weekday}", &weekday)
            .replace("{day}", &d.day.to_string())
            .replace("{month}", &month)
            .replace("{year}", &year.to_string())
            .replace("{era_name}", era.map(|e| e.name.as_str()).unwrap_or(""))
            .replace("{era}", era.map(|e| if e.abbr.is_empty() { e.name.as_str() } else { e.abbr.as_str() }).unwrap_or(""));
        // a festival day has no weekday: drop the "Moonday, " it would leave empty
        if weekday.is_empty() {
            out = out.trim_start_matches([',', ' ']).replace(" ,", ",");
        }
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Problems that make dates come out wrong, for the editor to show.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.months.is_empty() {
            out.push("The calendar has no months.".into());
        }
        let mut seen = std::collections::HashSet::new();
        for m in &self.months {
            if m.id.is_empty() {
                out.push(format!("Month '{}' has no id.", m.name));
            } else if !seen.insert(m.id.as_str()) {
                out.push(format!("Two months share the id '{}'.", m.id));
            }
            if m.days == 0 {
                out.push(format!("{} has no days.", m.name));
            }
        }
        if !self.epoch_weekday.is_empty() && !self.weekdays.contains(&self.epoch_weekday) {
            out.push(format!("Year 1 starts on '{}', which isn't one of the weekdays.", self.epoch_weekday));
        }
        out
    }
}

/// Who may see something.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    /// Only the DM, until a campaign reveals it to its players.
    #[default]
    Dm,
    /// Common knowledge: every campaign's players may see it.
    #[serde(alias = "players")]
    Lore,
}

/// An NPC, place, faction or anything else the world holds.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Entity {
    pub id: String,
    /// npc, location, faction, item, … (free text)
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub visibility: Visibility,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dm_notes: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// A creature id from the content packs, so the NPC can join a fight.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub statblock: String,
}

/// Something that happened, or will, in the world.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TimelineEvent {
    pub id: String,
    pub title: String,
    pub date: GameDate,
    /// history, secret, session, planned, … (free text)
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub visibility: Visibility,
    /// The campaign that made it happen (its save folder); empty for the
    /// world's own history.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub campaign: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entities: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

/// A world or region map. What a party has explored is kept by the campaign.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct SettingMap {
    /// The file name; not stored in the file.
    #[serde(skip)]
    pub id: String,
    pub name: String,
    /// The picture, relative to the setting folder.
    #[serde(default)]
    pub image: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<MapScale>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<MapLayer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<MapPin>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct MapScale {
    pub pixels_per_mile: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct MapLayer {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub visibility: Visibility,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct MapPin {
    pub entity: String,
    #[serde(default)]
    pub layer: String,
    pub x: f32,
    pub y: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reach() -> Calendar {
        let m = |id: &str, days: u32, festival: bool| Month { id: id.into(), name: id.into(), days, festival };
        Calendar {
            weekdays: ["Moonday", "Ashday", "Forgeday", "Tideday", "Starday", "Restday"].iter().map(|s| s.to_string()).collect(),
            epoch_weekday: "Moonday".into(),
            festivals_in_week: false,
            months: vec![m("thaw", 30, false), m("seedtide", 30, false), m("highsun", 31, false), m("emberwake", 1, true), m("goldfall", 30, false)],
            eras: vec![
                Era { id: "be".into(), name: "Before Embers".into(), abbr: "BE".into(), ends_year: Some(0), counts_backward: true, ..Default::default() },
                Era { id: "ae".into(), name: "After Embers".into(), abbr: "AE".into(), starts_year: Some(1), ..Default::default() },
            ],
            date_format: "{weekday}, {day} {month} {year} {era}".into(),
        }
    }

    fn date(year: i64, month: &str, day: u32) -> GameDate {
        GameDate { year, month: month.into(), day }
    }

    #[test]
    fn days_count_across_months_and_years_both_ways() {
        let c = reach();
        assert_eq!(c.year_length(), 122);
        for d in [date(1, "thaw", 1), date(1042, "emberwake", 1), date(-3, "goldfall", 30), date(0, "highsun", 31)] {
            assert_eq!(c.from_ordinal(c.ordinal(&d)), d);
        }
        assert_eq!(c.add_days(&date(1, "highsun", 31), 1), date(1, "emberwake", 1));
        assert_eq!(c.add_days(&date(1, "goldfall", 30), 1), date(2, "thaw", 1));
        assert_eq!(c.add_days(&date(1, "thaw", 1), -1), date(0, "goldfall", 30));
        assert_eq!(c.days_between(&date(1, "thaw", 1), &date(2, "thaw", 1)), 122);
        assert_eq!(c.add_months(&date(1, "highsun", 31), 1), date(1, "emberwake", 1));
        assert_eq!(c.add_months(&date(1, "goldfall", 5), 1), date(2, "thaw", 5));
    }

    #[test]
    fn festival_days_stand_outside_the_week() {
        let c = reach();
        assert_eq!(c.weekday(&date(1, "thaw", 1)), Some("Moonday"));
        assert_eq!(c.weekday(&date(1, "thaw", 7)), Some("Moonday"));
        // 91 weekdays before the festival: highsun 31 is day 91, a Moonday
        assert_eq!(c.weekday(&date(1, "highsun", 31)), Some("Moonday"));
        assert_eq!(c.weekday(&date(1, "emberwake", 1)), None);
        assert_eq!(c.weekday(&date(1, "goldfall", 1)), Some("Ashday"));
        assert_eq!(c.weekday(&date(0, "goldfall", 30)), Some("Restday"));
        assert_eq!(c.format(&date(1, "emberwake", 1)), "1 emberwake 1 AE");
    }

    #[test]
    fn eras_write_the_year_their_own_way() {
        let c = reach();
        assert_eq!(c.format(&date(1042, "thaw", 3)), "Restday, 3 thaw 1042 AE");
        assert_eq!(c.era_year(0).1, 1);
        assert_eq!(c.era_year(-9).1, 10);
        assert!(c.format(&date(-9, "thaw", 1)).ends_with("10 BE"));
    }

    #[test]
    fn a_date_in_a_removed_month_lands_on_a_real_one() {
        let mut c = reach();
        c.months.retain(|m| m.id != "highsun");
        assert_eq!(c.normalize(&date(5, "highsun", 31)), date(5, "thaw", 30));
        assert!(c.problems().is_empty());
        c.months[0].id = "seedtide".into();
        assert_eq!(c.problems().len(), 1);
    }

    #[test]
    fn the_old_players_visibility_reads_as_lore() {
        let e: Entity = toml::from_str("id = \"a\"\ntype = \"npc\"\nname = \"A\"\nvisibility = \"players\"\n").unwrap();
        assert_eq!(e.visibility, Visibility::Lore);
    }
}
