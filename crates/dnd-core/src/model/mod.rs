//! Data model. Everything here is plain `serde` data so it round-trips to and
//! from human-editable TOML files (content packs, characters, saved games).

pub mod character;
pub mod content;
pub mod map;
pub mod modifier;
pub mod rules;
pub mod state;

pub use character::*;
pub use content::*;
pub use map::*;
pub use modifier::*;
pub use rules::*;
pub use state::*;

use serde::{Deserialize, Serialize};

/// The six ability scores. Keys are always lower-case 3-letter codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Abilities {
    #[serde(default = "ten")]
    pub str: i32,
    #[serde(default = "ten")]
    pub dex: i32,
    #[serde(default = "ten")]
    pub con: i32,
    #[serde(default = "ten")]
    pub int: i32,
    #[serde(default = "ten")]
    pub wis: i32,
    #[serde(default = "ten")]
    pub cha: i32,
}

fn ten() -> i32 {
    10
}

pub const ABILITY_KEYS: [&str; 6] = ["str", "dex", "con", "int", "wis", "cha"];

impl Default for Abilities {
    fn default() -> Self {
        Self { str: 10, dex: 10, con: 10, int: 10, wis: 10, cha: 10 }
    }
}

impl Abilities {
    pub fn get(&self, key: &str) -> Option<i32> {
        Some(match key {
            "str" => self.str,
            "dex" => self.dex,
            "con" => self.con,
            "int" => self.int,
            "wis" => self.wis,
            "cha" => self.cha,
            _ => return None,
        })
    }
    pub fn get_mut(&mut self, key: &str) -> Option<&mut i32> {
        Some(match key {
            "str" => &mut self.str,
            "dex" => &mut self.dex,
            "con" => &mut self.con,
            "int" => &mut self.int,
            "wis" => &mut self.wis,
            "cha" => &mut self.cha,
            _ => return None,
        })
    }
    pub fn set(&mut self, key: &str, v: i32) {
        if let Some(slot) = self.get_mut(key) {
            *slot = v;
        }
    }
    /// Standard 5e modifier: floor((score - 10) / 2).
    pub fn modifier(&self, key: &str) -> i32 {
        self.get(key).map(ability_mod).unwrap_or(0)
    }
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, i32)> + '_ {
        ABILITY_KEYS.iter().map(move |k| (*k, self.get(k).unwrap()))
    }
}

pub fn ability_mod(score: i32) -> i32 {
    ((score - 10) as f64 / 2.0).floor() as i32
}

/// A named, levelled chunk of rules text with optional attached modifiers.
/// Used for species traits, class features, background features, feats and
/// creature traits/actions alike.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Feature {
    pub name: String,
    #[serde(default = "one")]
    pub level: u32,
    #[serde(default)]
    pub description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    /// Limited-use features, e.g. `uses = "1 + floor(level / 4)"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub uses: String,
    /// `short_rest`, `long_rest`, `dawn`, ... free text.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub recharge: String,
    /// Optional attack block for creature actions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<Attack>,
    /// A choice: the feats tagged with this word are the options
    /// (`options = "fighting_style"`). The character's picks are stored in
    /// `Character.choices` under this feature's name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub options: String,
    /// How many options to pick (formula, default 1), e.g.
    /// `"if(class.warlock.level >= 5, 3, 2)"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub choose: String,
    /// Spell ids this feature grants: always prepared, never counted
    /// against the prepared or known limits (domain spells, racial magic).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spells: Vec<String>,
    /// Spells the player picks for this feature, e.g. the high elf's
    /// `spell_choice = { count = 1, list = "wizard", level = 0 }`. The picks
    /// are stored in `Character.choices` under this feature's name and are
    /// granted like `spells`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell_choice: Option<SpellChoice>,
    /// How many skills this feature lets the player pick for expertise
    /// (formula), e.g. the rogue's `"if(class.rogue.level >= 6, 4, 2)"`.
    /// The picks are the character's `expertise`, from skills they are
    /// proficient in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub expertise: String,
    /// What using it costs in a fight: `"action"`, `"bonus_action"`,
    /// `"reaction"`, `"free"` for one used without an action (Action Surge,
    /// Sneak Attack) or `"passive"` for one always at work in a fight
    /// (Savage Attacks, Evasion). Such features are listed on the player's
    /// Combat tab.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub action: String,
    /// The ability its spells (granted or picked, its own and those of its
    /// picks) are cast with: an ability key (`"cha"`), or `"choice"` for the
    /// ability picked under it (an `ability_<key>` or `casting_<key>` option).
    /// Empty: none of its own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub spellcasting_ability: String,
}

/// A pick of spells a feature offers: how many, from which class's list
/// (empty means any list; `"cleric,wizard"` either) and of which spell level
/// (0 is a cantrip), optionally only of some schools (`"divination,enchantment"`),
/// only rituals, only spells that need an attack roll, or only the spells
/// named in `from`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SpellChoice {
    #[serde(default = "one")]
    pub count: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub list: String,
    #[serde(default)]
    pub level: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub school: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub ritual: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub attack: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<String>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// "a, b or c"
fn or_words(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

fn comma_list(s: &str) -> Vec<&str> {
    s.split(',').map(str::trim).filter(|x| !x.is_empty()).collect()
}

impl SpellChoice {
    /// "one wizard cantrip", "2 1st-level divination or enchantment spells",
    /// "one cantrip that needs an attack roll".
    pub fn describe(&self) -> String {
        let mut words: Vec<String> = Vec::new();
        if self.level > 0 {
            words.push(ordinal_level(self.level));
        }
        let schools = comma_list(&self.school);
        if !schools.is_empty() {
            words.push(or_words(&schools));
        }
        if self.ritual {
            words.push("ritual".into());
        }
        let lists = comma_list(&self.list);
        if !lists.is_empty() {
            words.push(or_words(&lists));
        }
        let noun = if self.level == 0 { "cantrip" } else { "spell" };
        words.push(if self.count == 1 { noun.to_string() } else { format!("{noun}s") });
        let mut out = format!("{} {}", if self.count == 1 { "one".to_string() } else { self.count.to_string() }, words.join(" "));
        if self.attack {
            out.push_str(if self.count == 1 { " that needs an attack roll" } else { " that need an attack roll" });
        }
        if !self.from.is_empty() {
            out.push_str(" from a short list");
        }
        out
    }

    /// Whether a spell is one this choice allows.
    pub fn allows(&self, spell: &Spell) -> bool {
        let lists = comma_list(&self.list);
        let schools = comma_list(&self.school);
        !spell.hidden
            && spell.level == self.level
            && (lists.is_empty() || spell.classes.iter().any(|c| lists.contains(&c.as_str())))
            && (schools.is_empty() || schools.iter().any(|s| s.eq_ignore_ascii_case(&spell.school)))
            && (!self.ritual || spell.ritual)
            && (!self.attack || spell.attack)
            && (self.from.is_empty() || self.from.contains(&spell.id))
    }
}

/// "1st-level", "2nd-level", ...
pub fn ordinal_level(n: u32) -> String {
    let suffix = match (n % 10, n % 100) {
        (1, x) if x != 11 => "st",
        (2, x) if x != 12 => "nd",
        (3, x) if x != 13 => "rd",
        _ => "th",
    };
    format!("{n}{suffix}-level")
}

fn one() -> u32 {
    1
}

/// Attack line for creature actions / weapon templates.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Attack {
    #[serde(default)]
    pub to_hit: i32,
    /// e.g. "reach 5 ft." or "range 80/320 ft."
    #[serde(default)]
    pub reach: String,
    /// Dice formula, e.g. "1d6 + 2".
    #[serde(default)]
    pub damage: String,
    #[serde(default)]
    pub damage_type: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub extra: String,
}
