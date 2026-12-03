//! Fills a fillable PDF character sheet (the usual three-page 5E sheet: the
//! sheet itself, a page for the character's looks and story, and a spell
//! page) with a character. The PDF is not part of the project: the apps look
//! for a file named [`TEMPLATE_FILE`] and hand its bytes to [`fill`].
//!
//! Each value is written into its form field together with a drawn
//! appearance, so the filled sheet shows the same in every viewer (also the
//! ones that don't draw form fields themselves, like Android's print screen).
//! The fields stay fields: the sheet can still be edited afterwards.

use crate::expr::fmt_bonus;
use crate::library::Library;
use crate::model::Character;
use crate::sheet::Sheet;
use lopdf::{dictionary, Document, Object, ObjectId, Stream, StringFormat};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// The file name the apps look for.
pub const TEMPLATE_FILE: &str = "5E_CharacterSheet_Fillable.pdf";

/// The template in the first of these folders that has one.
pub fn find_template<P: AsRef<Path>>(dirs: &[P]) -> Option<PathBuf> {
    dirs.iter().map(|d| d.as_ref().join(TEMPLATE_FILE)).find(|p| p.is_file())
}

/// Where the DM's side looks for the template: beside each content folder
/// (the folder that holds `content/` and `homebrew/`), then inside them.
pub fn template_dirs(content_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = content_dirs.iter().filter_map(|d| d.parent().map(Path::to_path_buf)).collect();
    dirs.extend(content_dirs.iter().cloned());
    dirs.dedup();
    dirs
}

/// A filled sheet, ready to be written to a file.
pub struct FilledSheet {
    pub pdf: Vec<u8>,
    /// How many form fields were given a value.
    pub filled: usize,
    /// What the sheet had no room for, for people ("3 features").
    pub left_out: Vec<String>,
}

/// One box of the form on a page.
struct Widget {
    /// The box itself, and the field it shows (the same object on this sheet).
    id: ObjectId,
    field: ObjectId,
    /// The field's name without spaces, in lower case ("spellsavedc2").
    name: String,
    text: bool,
    multiline: bool,
    /// 0 left, 1 centred, 2 right.
    align: i64,
    page: u32,
    /// left, bottom, right, top
    rect: [f32; 4],
    /// The name of a check box's "on" state.
    on: Option<Vec<u8>>,
}

impl Widget {
    fn w(&self) -> f32 {
        self.rect[2] - self.rect[0]
    }
    fn h(&self) -> f32 {
        self.rect[3] - self.rect[1]
    }
    fn mid_y(&self) -> f32 {
        (self.rect[1] + self.rect[3]) / 2.0
    }
    fn mid_x(&self) -> f32 {
        (self.rect[0] + self.rect[2]) / 2.0
    }
}

fn norm(name: &str) -> String {
    name.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase()
}

fn pdf_text(o: &Object) -> String {
    match o {
        Object::String(b, _) if b.starts_with(&[0xFE, 0xFF]) => {
            let u: Vec<u16> = b[2..].chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect();
            String::from_utf16_lossy(&u)
        }
        Object::String(b, _) => b.iter().map(|&c| c as char).collect(),
        _ => String::new(),
    }
}

fn number(o: &Object) -> Option<f32> {
    match o {
        Object::Integer(i) => Some(*i as f32),
        Object::Real(r) => Some(*r),
        _ => None,
    }
}

/// What a field hands down to the boxes under it.
#[derive(Clone, Default)]
struct Inherited {
    name: String,
    kind: Vec<u8>,
    flags: i64,
    align: i64,
    field: Option<ObjectId>,
}

fn collect(doc: &Document, id: ObjectId, mut inherited: Inherited, pages: &HashMap<ObjectId, u32>, out: &mut Vec<Widget>, depth: u32) {
    let Ok(d) = doc.get_dictionary(id) else { return };
    if let Ok(t) = d.get(b"T") {
        let t = pdf_text(t);
        inherited.name = if inherited.name.is_empty() { t } else { format!("{}.{t}", inherited.name) };
        inherited.field = Some(id);
    }
    if let Ok(Object::Name(n)) = d.get(b"FT") {
        inherited.kind = n.clone();
    }
    if let Ok(Object::Integer(f)) = d.get(b"Ff") {
        inherited.flags = *f;
    }
    if let Ok(Object::Integer(q)) = d.get(b"Q") {
        inherited.align = *q;
    }
    let kids: Vec<ObjectId> = d.get(b"Kids").ok().and_then(|k| doc.dereference(k).ok()).and_then(|(_, k)| k.as_array().ok()).map(|a| a.iter().filter_map(|k| k.as_reference().ok()).collect()).unwrap_or_default();
    let rect: Option<Vec<f32>> = d.get(b"Rect").ok().and_then(|r| doc.dereference(r).ok()).and_then(|(_, r)| r.as_array().ok()).map(|a| a.iter().filter_map(number).collect());
    if let (Some(rect), Some(field)) = (rect.filter(|r| r.len() == 4), inherited.field) {
        let on = d
            .get(b"AP")
            .ok()
            .and_then(|a| doc.dereference(a).ok())
            .and_then(|(_, a)| a.as_dict().ok())
            .and_then(|a| a.get(b"N").ok())
            .and_then(|n| doc.dereference(n).ok())
            .and_then(|(_, n)| n.as_dict().ok())
            .and_then(|n| n.iter().map(|(k, _)| k.clone()).find(|k| k.as_slice() != b"Off"));
        out.push(Widget {
            id,
            field,
            name: norm(&inherited.name),
            text: inherited.kind == b"Tx",
            multiline: inherited.flags & 0x1000 != 0,
            align: inherited.align,
            page: d.get(b"P").ok().and_then(|p| p.as_reference().ok()).and_then(|p| pages.get(&p)).copied().unwrap_or(0),
            rect: [rect[0].min(rect[2]), rect[1].min(rect[3]), rect[0].max(rect[2]), rect[1].max(rect[3])],
            on: if inherited.kind == b"Btn" { on } else { None },
        });
    }
    if depth < 12 {
        for k in kids {
            collect(doc, k, inherited.clone(), pages, out, depth + 1);
        }
    }
}

// ---- text: Helvetica in Windows' Latin encoding -----------------------------

/// The text in the bytes of the font's encoding (Windows Latin 1); what the
/// font cannot show becomes something near it, or "?".
fn encode(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\r' => {}
            '\n' => out.push(b'\n'),
            '\t' | '\u{a0}' => out.push(b' '),
            ' '..='~' => out.push(c as u8),
            '\u{ad}' | '\u{2212}' | '\u{2010}' | '\u{2011}' => out.push(b'-'),
            '\u{a1}'..='\u{ff}' => out.push(c as u32 as u8),
            '\u{2022}' => out.push(0x95),
            '\u{2026}' => out.push(0x85),
            '\u{2014}' => out.push(0x97),
            '\u{2013}' => out.push(0x96),
            '\u{2018}' => out.push(0x91),
            '\u{2019}' => out.push(0x92),
            '\u{201c}' => out.push(0x93),
            '\u{201d}' => out.push(0x94),
            '\u{20ac}' => out.push(0x80),
            '\u{2122}' => out.push(0x99),
            '\u{152}' => out.push(0x8C),
            '\u{153}' => out.push(0x9C),
            '\u{160}' => out.push(0x8A),
            '\u{161}' => out.push(0x9A),
            '\u{17d}' => out.push(0x8E),
            '\u{17e}' => out.push(0x9E),
            '\u{178}' => out.push(0x9F),
            '\u{2605}' | '\u{2606}' => out.push(b'*'),
            '\u{2713}' | '\u{2714}' => out.push(b'x'),
            '\u{2192}' => out.extend_from_slice(b"->"),
            _ => out.push(b'?'),
        }
    }
    out
}

/// Widths of Helvetica's letters ' ' to '~', in thousandths of the font size.
const ASCII_WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/// Widths of the letters 0xA0 to 0xFF.
const LATIN_WIDTHS: [u16; 96] = [
    278, 333, 556, 556, 556, 556, 260, 556, 333, 737, 370, 556, 584, 333, 737, 333, 400, 584, 333, 333, 333, 556, 537, 278, 333, 333, 365, 556, 834, 834, 834, 611, 667, 667, 667, 667, 667, 667, 1000, 722, 667, 667, 667, 667, 278, 278, 278, 278,
    722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611, 556, 556, 556, 556, 556, 556, 889, 500, 556, 556, 556, 556, 278, 278, 278, 278, 556, 556, 556, 556, 556, 556, 556, 584, 611, 556, 556, 556, 556, 500, 556, 500,
];

fn glyph_width(b: u8) -> f32 {
    let w = match b {
        0x20..=0x7E => ASCII_WIDTHS[(b - 0x20) as usize],
        0xA0..=0xFF => LATIN_WIDTHS[(b - 0xA0) as usize],
        0x85 | 0x97 | 0x99 | 0x8C => 1000,
        0x95 => 350,
        0x91 | 0x92 => 222,
        0x93 | 0x94 => 333,
        0x9C => 944,
        _ => 556,
    };
    w as f32 / 1000.0
}

fn text_width(bytes: &[u8], size: f32) -> f32 {
    bytes.iter().map(|b| glyph_width(*b)).sum::<f32>() * size
}

/// The text broken into lines no wider than `max`, at this font size.
fn wrap(bytes: &[u8], size: f32, max: f32) -> Vec<Vec<u8>> {
    let mut lines: Vec<Vec<u8>> = Vec::new();
    for para in bytes.split(|b| *b == b'\n') {
        let mut line: Vec<u8> = Vec::new();
        for word in para.split(|b| *b == b' ').filter(|w| !w.is_empty()) {
            let mut word = word.to_vec();
            loop {
                let mut tried = line.clone();
                if !tried.is_empty() {
                    tried.push(b' ');
                }
                tried.extend_from_slice(&word);
                if text_width(&tried, size) <= max {
                    line = tried;
                    break;
                }
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                    continue;
                }
                // a word wider than the box: as much of it as fits, the rest goes on
                let mut n = 1;
                while n < word.len() && text_width(&word[..n + 1], size) <= max {
                    n += 1;
                }
                lines.push(word[..n].to_vec());
                word.drain(..n);
                if word.is_empty() {
                    break;
                }
            }
        }
        lines.push(line);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines
}

// the room kept free inside a box, the sizes a box of several lines is tried at, and the line height
const PAD: f32 = 2.0;
const MULTI_MAX: f32 = 9.0;
const MULTI_MIN: f32 = 5.5;
const LEADING: f32 = 1.16;

/// How many lines fit a box of this height.
fn lines_that_fit(h: f32, size: f32) -> usize {
    ((h - 2.0 * PAD) / (size * LEADING)).floor().max(1.0) as usize
}

/// The biggest size (down to `min`) at which the text fits a box of several lines.
fn fitting_size(bytes: &[u8], w: f32, h: f32, min: f32) -> Option<f32> {
    let mut size = MULTI_MAX;
    while size >= min - 0.01 {
        if wrap(bytes, size, w - 2.0 * PAD).len() <= lines_that_fit(h, size) {
            return Some(size);
        }
        size -= 0.5;
    }
    None
}

/// How many of these entries (one a line) fit a box together, at a size still easy to read.
fn entries_that_fit(entries: &[String], w: f32, h: f32) -> usize {
    let mut n = entries.len();
    while n > 0 && fitting_size(&encode(&entries[..n].join("\n")), w, h, 6.5).is_none() {
        n -= 1;
    }
    n
}

fn pdf_string(bytes: &[u8], out: &mut Vec<u8>) {
    out.push(b'(');
    for &b in bytes {
        match b {
            b'(' | b')' | b'\\' => {
                out.push(b'\\');
                out.push(b);
            }
            0x20..=0x7E => out.push(b),
            _ => out.extend_from_slice(format!("\\{b:03o}").as_bytes()),
        }
    }
    out.push(b')');
}

/// What draws the text in its box. `true` comes back with it when the text was cut short.
fn appearance(text: &str, wd: &Widget) -> (Vec<u8>, bool) {
    let (w, h) = (wd.w(), wd.h());
    let bytes = encode(text);
    let mut cut = false;
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(format!("/Tx BMC\nq\n1 1 {:.2} {:.2} re W n\nBT\n0 g\n", (w - 2.0).max(0.0), (h - 2.0).max(0.0)).as_bytes());
    let (size, lines, first, step) = if wd.multiline {
        let size = fitting_size(&bytes, w, h, MULTI_MIN).unwrap_or(MULTI_MIN);
        let mut lines = wrap(&bytes, size, w - 2.0 * PAD);
        let room = lines_that_fit(h, size);
        if lines.len() > room {
            lines.truncate(room);
            cut = true;
            if let Some(last) = lines.last_mut() {
                while !last.is_empty() && text_width(last, size) + glyph_width(0x85) * size > w - 2.0 * PAD {
                    last.pop();
                }
                last.push(0x85);
            }
        }
        (size, lines, h - PAD - size * 0.93, size * LEADING)
    } else {
        let line: Vec<u8> = bytes.iter().map(|b| if *b == b'\n' { b' ' } else { *b }).collect();
        let mut size = (h * 0.72).clamp(4.0, 18.0);
        let wide = text_width(&line, size);
        if wide > w - 2.0 * PAD && wide > 0.0 {
            size = (size * (w - 2.0 * PAD) / wide).max(3.5);
        }
        (size, vec![line], (h - size * 0.718) / 2.0, 0.0)
    };
    out.extend_from_slice(format!("/Helv {size:.2} Tf\n").as_bytes());
    for (i, line) in lines.iter().enumerate() {
        let wide = text_width(line, size);
        let x = match wd.align {
            1 => ((w - wide) / 2.0).max(PAD),
            2 => (w - PAD - wide).max(PAD),
            _ => PAD,
        };
        out.extend_from_slice(format!("1 0 0 1 {:.2} {:.2} Tm\n", x, first - step * i as f32).as_bytes());
        pdf_string(line, &mut out);
        out.extend_from_slice(b" Tj\n");
    }
    out.extend_from_slice(b"ET\nQ\nEMC\n");
    (out, cut)
}

/// The value of a text field: plain when it can be, else UTF-16.
fn value_string(text: &str) -> Object {
    if text.chars().all(|c| (' '..='~').contains(&c) || c == '\n') {
        Object::String(text.replace('\n', "\r").into_bytes(), StringFormat::Literal)
    } else {
        let mut b = vec![0xFE, 0xFF];
        for u in text.replace('\n', "\r").encode_utf16() {
            b.extend_from_slice(&u.to_be_bytes());
        }
        Object::String(b, StringFormat::Hexadecimal)
    }
}

// ---- what goes where -------------------------------------------------------

const ABILITY_NAMES: [(&str, &str); 6] = [("str", "strength"), ("dex", "dexterity"), ("con", "constitution"), ("int", "intelligence"), ("wis", "wisdom"), ("cha", "charisma")];

/// The sheet's skill boxes: the field with the bonus, the check box beside it, and our skill.
const SKILLS: [(&str, u32, &str); 18] = [
    ("acrobatics", 23, "acrobatics"),
    ("animal", 24, "animal_handling"),
    ("arcana", 25, "arcana"),
    ("athletics", 26, "athletics"),
    ("deception", 27, "deception"),
    ("history", 28, "history"),
    ("insight", 29, "insight"),
    ("intimidation", 30, "intimidation"),
    ("investigation", 31, "investigation"),
    ("medicine", 32, "medicine"),
    ("nature", 33, "nature"),
    ("perception", 34, "perception"),
    ("performance", 35, "performance"),
    ("persuasion", 36, "persuasion"),
    ("religion", 37, "religion"),
    ("sleightofhand", 38, "sleight_of_hand"),
    ("stealth", 39, "stealth"),
    ("survival", 40, "survival"),
];

/// The check boxes of the saving throws, in the order of the abilities.
const SAVE_BOXES: [u32; 6] = [11, 18, 19, 20, 21, 22];

struct Filler {
    widgets: Vec<Widget>,
    by_name: HashMap<String, usize>,
    texts: BTreeMap<usize, String>,
    checks: Vec<usize>,
    left_out: Vec<String>,
}

impl Filler {
    fn find(&self, name: &str) -> Option<usize> {
        self.by_name.get(name).copied()
    }

    fn text(&mut self, name: &str, value: impl Into<String>) {
        let value = value.into();
        if let Some(i) = self.find(name).filter(|i| self.widgets[*i].text) {
            if !value.trim().is_empty() {
                self.texts.insert(i, value);
            }
        }
    }

    fn check(&mut self, name: &str) {
        if let Some(i) = self.find(name).filter(|i| self.widgets[*i].on.is_some()) {
            self.checks.push(i);
        }
    }

    /// One entry a line in a box, what doesn't fit in the next box, and a
    /// note of what fits neither.
    fn list(&mut self, boxes: &[&str], entries: &[String], what: &str) {
        let mut rest = entries;
        for name in boxes {
            let Some(i) = self.find(name).filter(|i| self.widgets[*i].text) else { continue };
            let n = entries_that_fit(rest, self.widgets[i].w(), self.widgets[i].h());
            if n > 0 {
                self.texts.insert(i, rest[..n].join("\n"));
            }
            rest = &rest[n..];
            if rest.is_empty() {
                return;
            }
        }
        if !rest.is_empty() {
            self.left_out.push(format!("{} {what}", rest.len()));
        }
    }
}

fn plural(n: u32, die: &str) -> String {
    format!("{n}{die}")
}

fn put_basics(f: &mut Filler, s: &Sheet) {
    f.text("charactername", &s.name);
    f.text("charactername2", &s.name);
    f.text("classlevel", &s.class_line);
    f.text("background", &s.background);
    f.text("playername", &s.player);
    f.text("race", &s.species);
    f.text("alignment", &s.alignment);
    f.text("xp", s.xp.to_string());
    if s.inspiration {
        f.text("inspiration", "Yes");
    }
    f.text("profbonus", fmt_bonus(s.proficiency_bonus as i64));
    f.text("ac", s.ac.to_string());
    f.text("initiative", fmt_bonus(s.initiative as i64));
    f.text("speed", format!("{} ft", s.speed));
    f.text("hpmax", s.hp_max.to_string());
    f.text("hpcurrent", s.hp_current.to_string());
    if s.hp_temp > 0 {
        f.text("hptemp", s.hp_temp.to_string());
    }
    let total: Vec<String> = s.hit_dice.iter().map(|(d, n)| plural(*n, d)).collect();
    let left: Vec<String> = s.hit_dice.iter().map(|(d, n)| plural(n.saturating_sub(s.hit_dice_used.get(d).copied().unwrap_or(0)), d)).collect();
    f.text("hdtotal", total.join(" + "));
    f.text("hd", left.join(" + "));
    for n in 0..s.death_saves.successes.min(3) {
        f.check(&format!("checkbox{}", 12 + n));
    }
    for n in 0..s.death_saves.failures.min(3) {
        f.check(&format!("checkbox{}", 15 + n));
    }
    f.text("passive", s.passive_perception.to_string());
    let c = &s.currency;
    for (name, n) in [("cp", c.cp), ("sp", c.sp), ("ep", c.ep), ("gp", c.gp), ("pp", c.pp)] {
        f.text(name, n.to_string());
    }

    // abilities, saving throws and skills
    for (i, (key, long)) in ABILITY_NAMES.iter().enumerate() {
        let score = s.abilities.get(key).unwrap_or(10);
        let modifier = s.ability_mods.get(*key).copied().unwrap_or_else(|| crate::model::ability_mod(score));
        f.text(key, score.to_string());
        f.text(&format!("{key}mod"), fmt_bonus(modifier as i64));
        if let Some(save) = s.saves.iter().find(|x| x.key == *key) {
            f.text(&format!("st{long}"), fmt_bonus(save.bonus as i64));
            if save.proficient {
                f.check(&format!("checkbox{}", SAVE_BOXES[i]));
            }
        }
    }
    for (field, check, key) in SKILLS {
        if let Some(skill) = s.skills.iter().find(|x| x.key == key) {
            f.text(field, fmt_bonus(skill.bonus as i64));
            if skill.proficient || skill.expertise {
                f.check(&format!("checkbox{check}"));
            }
        }
    }
    let other: Vec<&str> = s.skills.iter().filter(|x| !SKILLS.iter().any(|(_, _, k)| *k == x.key)).map(|x| x.name.as_str()).collect();
    if !other.is_empty() {
        f.left_out.push(format!("skills the sheet has no line for ({})", other.join(", ")));
    }

    // proficiencies, languages and senses
    let p = &s.proficiencies;
    let mut lines: Vec<String> = Vec::new();
    for (label, list) in [("Armor", &p.armor), ("Weapons", &p.weapons), ("Tools", &p.tools), ("Languages", &p.languages)] {
        if !list.is_empty() {
            lines.push(format!("{label}: {}", list.join(", ").replace('_', " ")));
        }
    }
    if s.darkvision > 0 {
        lines.push(format!("Senses: darkvision {} ft", s.darkvision));
    }
    let speeds: Vec<String> = s.speeds.iter().filter(|(k, _)| k.as_str() != "walk").map(|(k, v)| format!("{k} {v} ft")).collect();
    if !speeds.is_empty() {
        lines.push(format!("Speeds: {}", speeds.join(", ")));
    }
    let expert: Vec<&str> = s.skills.iter().filter(|x| x.expertise).map(|x| x.name.as_str()).collect();
    if !expert.is_empty() {
        lines.push(format!("Expertise: {}", expert.join(", ")));
    }
    f.text("proficiencieslang", lines.join("\n"));
}

fn put_attacks(f: &mut Filler, s: &Sheet) {
    let rows = [("wpnname", "wpn1atkbonus", "wpn1damage"), ("wpnname2", "wpn2atkbonus", "wpn2damage"), ("wpnname3", "wpn3atkbonus", "wpn3damage")];
    let on_rows = if rows.iter().all(|(n, _, _)| f.find(n).is_some()) { rows.len() } else { 0 };
    for (a, (name, bonus, damage)) in s.attacks.iter().zip(rows).take(on_rows) {
        f.text(name, &a.name);
        f.text(bonus, fmt_bonus(a.bonus as i64));
        f.text(damage, format!("{} {}", a.damage, a.damage_type));
    }
    let mut lines: Vec<String> = s
        .attacks
        .iter()
        .skip(on_rows)
        .map(|a| {
            let range = if a.range.trim().is_empty() { String::new() } else { format!(", {}", a.range.trim()) };
            format!("{}: {} to hit, {} {}{range}", a.name, fmt_bonus(a.bonus as i64), a.damage, a.damage_type)
        })
        .collect();
    // the ranges of the three attacks in the rows above, which have no column for them
    for a in s.attacks.iter().take(on_rows).filter(|a| a.range.contains('/')) {
        lines.push(format!("{}: range {}", a.name, a.range.trim()));
    }
    for b in &s.spellcasting {
        lines.push(format!("{} spells: save DC {}, {} to hit", b.class_name, b.save_dc, fmt_bonus(b.attack_bonus as i64)));
    }
    f.text("attacksspellcasting", lines.join("\n"));
}

fn put_lists(f: &mut Filler, s: &Sheet) {
    // features and traits: the names (the cheat sheet export has them in full)
    let features: Vec<String> = s
        .features
        .iter()
        .map(|x| {
            let mut notes: Vec<String> = Vec::new();
            if !x.source.is_empty() {
                notes.push(x.source.clone());
            }
            if let Some(u) = x.uses {
                notes.push(format!("{u}/{}", if x.recharge.is_empty() { "rest".to_string() } else { x.recharge.replace('_', " ") }));
            }
            let picked = if x.chosen.is_empty() { String::new() } else { format!(": {}", x.chosen.join(", ")) };
            if notes.is_empty() {
                format!("\u{2022} {}{picked}", x.name)
            } else {
                format!("\u{2022} {}{picked} ({})", x.name, notes.join("; "))
            }
        })
        .collect();
    f.list(&["featuresandtraits", "feat+traits"], &features, "features");

    let mut gear: Vec<String> = s
        .inventory
        .iter()
        .map(|i| {
            let mut line = if i.qty == 1 { i.name.clone() } else { format!("{} x{}", i.name, i.qty) };
            if i.equipped {
                line.push_str(" (equipped)");
            }
            if i.attuned {
                line.push_str(" (attuned)");
            }
            line
        })
        .collect();
    if !gear.is_empty() {
        gear.push(format!("Weight {} / {} lb", s.total_weight, s.carrying_capacity));
    }
    f.list(&["equipment", "treasure"], &gear, "items");
}

fn put_persona(f: &mut Filler, ch: &Character) {
    f.text("personalitytraits", &ch.personality);
    f.text("ideals", &ch.ideals);
    f.text("bonds", &ch.bonds);
    f.text("flaws", &ch.flaws);
    // the sheet has no box for how the character looks (only age, height, eyes...): it opens the backstory
    let mut story: Vec<String> = Vec::new();
    if !ch.appearance.trim().is_empty() {
        story.push(format!("Appearance: {}", ch.appearance.trim()));
    }
    if !ch.backstory.trim().is_empty() {
        story.push(ch.backstory.trim().to_string());
    }
    f.text("backstory", story.join("\n\n"));
}

/// The spell page. Its fields have numbers for names, so they are told apart
/// by where they sit: three columns of lines, each "slots" box starting the
/// next spell level; the lines above the first one are the cantrips.
fn put_spells(f: &mut Filler, s: &Sheet, ch: Option<&Character>, lib: &Library) {
    if let Some(first) = s.spellcasting.first() {
        let join = |v: Vec<String>| {
            let mut seen: Vec<String> = Vec::new();
            for x in v {
                if !seen.contains(&x) {
                    seen.push(x);
                }
            }
            seen.join(" / ")
        };
        let _ = first;
        f.text("spellcastingclass2", join(s.spellcasting.iter().map(|b| b.class_name.clone()).collect()));
        f.text("spellcastingability2", join(s.spellcasting.iter().map(|b| b.ability.to_uppercase()).collect()));
        f.text("spellsavedc2", join(s.spellcasting.iter().map(|b| b.save_dc.to_string()).collect()));
        f.text("spellatkbonus2", join(s.spellcasting.iter().map(|b| fmt_bonus(b.attack_bonus as i64)).collect()));
    }

    // the lines of each level, top to bottom, and its two slot boxes
    let lines: Vec<usize> = (0..f.widgets.len()).filter(|i| f.widgets[*i].text && f.widgets[*i].name.starts_with("spells") && f.widgets[*i].name[6..].chars().all(|c| c.is_ascii_digit())).collect();
    let totals: Vec<usize> = (0..f.widgets.len()).filter(|i| f.widgets[*i].text && f.widgets[*i].name.starts_with("slotstotal")).collect();
    if lines.is_empty() {
        return;
    }
    // the columns, left to right: lines whose left edges are close together
    let mut lefts: Vec<f32> = lines.iter().map(|i| f.widgets[*i].rect[0]).collect();
    lefts.sort_by(|a, b| a.total_cmp(b));
    let mut columns: Vec<f32> = Vec::new();
    for x in lefts {
        if columns.last().is_none_or(|c| x - c > 40.0) {
            columns.push(x);
        }
    }
    let column_of = |w: &Widget| columns.iter().rposition(|c| w.mid_x() > *c - 10.0).unwrap_or(0);
    let page = f.widgets[lines[0]].page;
    let mut marks: Vec<(usize, f32, bool, usize)> = Vec::new();
    for i in lines.iter().chain(&totals) {
        let w = &f.widgets[*i];
        if w.page == page {
            marks.push((column_of(w), w.mid_y(), w.name.starts_with("slotstotal"), *i));
        }
    }
    marks.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    let mut level_lines: Vec<Vec<usize>> = vec![Vec::new()];
    let mut level_total: Vec<Option<usize>> = vec![None];
    for (_, _, is_total, i) in marks {
        if is_total {
            level_lines.push(Vec::new());
            level_total.push(Some(i));
        } else if let Some(last) = level_lines.last_mut() {
            last.push(i);
        }
    }

    // the spells the character has, by level then name, and whether each is prepared
    let mut ids: Vec<&String> = s.spells_known.iter().chain(&s.spells_prepared).chain(&s.spells_granted).collect();
    ids.sort();
    ids.dedup();
    let mut spells: Vec<(u32, String, bool)> = ids
        .into_iter()
        .map(|id| match lib.spells.get(id) {
            Some(sp) => (sp.level, sp.name.clone(), s.spells_prepared.contains(id) || s.spells_granted.contains(id)),
            None => (u32::MAX, id.replace('_', " "), s.spells_prepared.contains(id)),
        })
        .collect();
    spells.sort();

    let mut unplaced = 0;
    for level in 0..level_lines.len().max(10) {
        let here: Vec<&(u32, String, bool)> = spells.iter().filter(|x| x.0 as usize == level).collect();
        let Some(boxes) = level_lines.get(level) else {
            unplaced += here.len();
            continue;
        };
        // the slots of this level
        if let Some(total) = level_total[level] {
            let n = s.spell_slots.get(level - 1).copied().unwrap_or(0);
            let used = s.spell_slots_used.get(level - 1).copied().unwrap_or(0).min(n);
            let pact = s.pact_slots.filter(|(n, l)| *l as usize == level && *n > 0).map(|(n, _)| n);
            let pact_used = pact.map(|n| ch.map(|c| c.spells.pact_slots_used).unwrap_or(0).min(n));
            let show = |slots: u32, pact: Option<u32>| match (slots, pact) {
                (0, Some(p)) => format!("{p} pact"),
                (n, Some(p)) => format!("{n} + {p} pact"),
                (n, None) => n.to_string(),
            };
            if n > 0 || pact.is_some() {
                let (t, tw) = (show(n, pact), &f.widgets[total]);
                // the box beside it, on the same row, is labelled "slots expended" (though its field is named "remaining")
                let remaining = (0..f.widgets.len()).find(|i| f.widgets[*i].name.starts_with("slotsremaining") && f.widgets[*i].page == page && (f.widgets[*i].mid_y() - tw.mid_y()).abs() < 4.0 && column_of(&f.widgets[*i]) == column_of(tw));
                f.texts.insert(total, t);
                if let Some(r) = remaining {
                    f.texts.insert(r, (used + pact_used.unwrap_or(0)).to_string());
                }
            }
        }
        for (k, spell) in here.iter().enumerate() {
            let Some(&line) = boxes.get(k) else {
                unplaced += 1;
                continue;
            };
            // more spells than lines: the last line takes the rest, side by side
            if k + 1 == boxes.len() && here.len() > boxes.len() {
                f.texts.insert(line, here[k..].iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join(", "));
                break;
            }
            f.texts.insert(line, spell.1.clone());
            if spell.2 && level > 0 {
                let lw = &f.widgets[line];
                let tick = (0..f.widgets.len()).find(|i| {
                    let c = &f.widgets[*i];
                    c.on.is_some() && c.page == page && (c.mid_y() - lw.mid_y()).abs() < 5.0 && c.rect[2] <= lw.rect[0] + 2.0 && lw.rect[0] - c.rect[2] < 15.0
                });
                if let Some(t) = tick {
                    f.checks.push(t);
                }
            }
        }
    }
    unplaced += spells.iter().filter(|x| x.0 == u32::MAX).count();
    if unplaced > 0 {
        f.left_out.push(format!("{unplaced} spells"));
    }
}

/// Fill the template with a character. `ch` gives what the worked-out sheet
/// doesn't have: personality, ideals, bonds, flaws, appearance and backstory.
pub fn fill(template: &[u8], s: &Sheet, ch: Option<&Character>, lib: &Library) -> Result<FilledSheet, String> {
    let mut doc = Document::load_mem(template).map_err(|e| format!("The PDF could not be read ({e})"))?;
    if doc.is_encrypted() {
        return Err("The PDF is locked with a password".into());
    }
    let pages: HashMap<ObjectId, u32> = doc.get_pages().into_iter().map(|(n, id)| (id, n)).collect();
    let form_ref = doc.catalog().ok().and_then(|c| c.get(b"AcroForm").ok()).cloned();
    let form_id = form_ref.as_ref().and_then(|f| f.as_reference().ok());
    let form = form_ref.as_ref().and_then(|f| doc.dereference(f).ok()).and_then(|(_, f)| f.as_dict().ok()).ok_or("The PDF has no form to fill in")?;
    let roots: Vec<ObjectId> = form.get(b"Fields").ok().and_then(|f| doc.dereference(f).ok()).and_then(|(_, f)| f.as_array().ok()).map(|a| a.iter().filter_map(|k| k.as_reference().ok()).collect()).unwrap_or_default();
    let mut widgets: Vec<Widget> = Vec::new();
    for r in roots {
        collect(&doc, r, Inherited::default(), &pages, &mut widgets, 0);
    }
    let mut by_name: HashMap<String, usize> = HashMap::new();
    for (i, w) in widgets.iter().enumerate() {
        by_name.entry(w.name.clone()).or_insert(i);
    }
    let mut f = Filler { widgets, by_name, texts: BTreeMap::new(), checks: Vec::new(), left_out: Vec::new() };
    if f.find("charactername").is_none() || f.find("classlevel").is_none() {
        return Err("This PDF isn't the fillable 5E character sheet: it has no fields named CharacterName and ClassLevel".into());
    }

    put_basics(&mut f, s);
    put_attacks(&mut f, s);
    put_lists(&mut f, s);
    if let Some(ch) = ch {
        put_persona(&mut f, ch);
    }
    put_spells(&mut f, s, ch, lib);

    // the font the values are drawn in
    let font = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let mut cut: Vec<String> = Vec::new();
    for (i, text) in &f.texts {
        let w = &f.widgets[*i];
        let (content, was_cut) = appearance(text, w);
        if was_cut {
            cut.push(w.name.clone());
        }
        let stream = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Form",
                "BBox" => vec![0.into(), 0.into(), Object::Real(w.w()), Object::Real(w.h())],
                "Resources" => dictionary! { "Font" => dictionary! { "Helv" => font } },
            },
            content,
        );
        let ap = doc.add_object(stream);
        if let Ok(d) = doc.get_object_mut(w.field).and_then(Object::as_dict_mut) {
            d.set("V", value_string(text));
            d.remove(b"RV");
        }
        if let Ok(d) = doc.get_object_mut(w.id).and_then(Object::as_dict_mut) {
            d.set("AP", dictionary! { "N" => ap });
        }
    }
    for i in &f.checks {
        let w = &f.widgets[*i];
        let Some(on) = w.on.clone() else { continue };
        if let Ok(d) = doc.get_object_mut(w.field).and_then(Object::as_dict_mut) {
            d.set("V", Object::Name(on.clone()));
        }
        if let Ok(d) = doc.get_object_mut(w.id).and_then(Object::as_dict_mut) {
            d.set("AS", Object::Name(on));
        }
    }
    // the values come with their drawings: a viewer need not make its own
    let drop_flag = |d: &mut lopdf::Dictionary| {
        d.remove(b"NeedAppearances");
    };
    match form_id {
        Some(id) => {
            if let Ok(d) = doc.get_object_mut(id).and_then(Object::as_dict_mut) {
                drop_flag(d);
            }
        }
        None => {
            if let Ok(d) = doc.catalog_mut().and_then(|c| c.get_mut(b"AcroForm")).and_then(Object::as_dict_mut) {
                drop_flag(d);
            }
        }
    }
    if !cut.is_empty() {
        f.left_out.push(format!("the end of the text in {}", cut.join(", ")));
    }

    let mut pdf: Vec<u8> = Vec::new();
    doc.save_to(&mut pdf).map_err(|e| format!("The filled PDF could not be written ({e})"))?;
    Ok(FilledSheet { pdf, filled: f.texts.len() + f.checks.len(), left_out: f.left_out })
}

/// The value of every filled-in field of a PDF, by field name: what a test
/// (or a curious person) reads back from a filled sheet.
pub fn read_values(pdf: &[u8]) -> Result<BTreeMap<String, String>, String> {
    let doc = Document::load_mem(pdf).map_err(|e| e.to_string())?;
    let form = doc.catalog().ok().and_then(|c| c.get(b"AcroForm").ok()).and_then(|f| doc.dereference(f).ok()).and_then(|(_, f)| f.as_dict().ok()).ok_or("no form")?;
    let roots: Vec<ObjectId> = form.get(b"Fields").ok().and_then(|f| doc.dereference(f).ok()).and_then(|(_, f)| f.as_array().ok()).map(|a| a.iter().filter_map(|k| k.as_reference().ok()).collect()).unwrap_or_default();
    let mut out = BTreeMap::new();
    let mut todo: Vec<(ObjectId, u32)> = roots.into_iter().map(|r| (r, 0)).collect();
    while let Some((id, depth)) = todo.pop() {
        let Ok(d) = doc.get_dictionary(id) else { continue };
        if let (Ok(t), Ok(v)) = (d.get(b"T"), d.get(b"V")) {
            let v = match v {
                Object::Name(n) => String::from_utf8_lossy(n).to_string(),
                other => pdf_text(other).replace('\r', "\n"),
            };
            if !v.is_empty() && v != "Off" {
                out.insert(pdf_text(t).trim().to_string(), v);
            }
        }
        if depth < 12 {
            if let Some(kids) = d.get(b"Kids").ok().and_then(|k| doc.dereference(k).ok()).and_then(|(_, k)| k.as_array().ok()) {
                todo.extend(kids.iter().filter_map(|k| k.as_reference().ok()).map(|k| (k, depth + 1)));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_wrapped_to_the_width_of_its_box() {
        let lines = wrap(&encode("Armor: light armor, medium armor, shields\nLanguages: Common, Elvish"), 8.0, 100.0);
        assert!(lines.len() >= 3, "{}", lines.len());
        assert!(lines.iter().all(|l| text_width(l, 8.0) <= 100.0));
        // a word wider than the box is broken, not lost
        let long = wrap(b"Supercalifragilisticexpialidocious", 10.0, 60.0);
        assert!(long.len() > 1);
        assert_eq!(long.concat(), b"Supercalifragilisticexpialidocious");
    }

    #[test]
    fn letters_the_font_lacks_become_something_near() {
        assert_eq!(encode("Caf\u{e9} \u{2014} \u{2605}\u{4e2d}"), vec![b'C', b'a', b'f', 0xE9, b' ', 0x97, b' ', b'*', b'?']);
    }

    #[test]
    fn something_that_is_not_a_pdf_is_refused() {
        let lib = Library::new();
        assert!(fill(b"hello", &Sheet::default(), None, &lib).is_err());
    }
}
