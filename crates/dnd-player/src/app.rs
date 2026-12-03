//! Application state and screen routing.

use crate::client::{Client, Cmd, Evt};
use crate::store::{Config, Store};
use crate::theme;
use crate::ui;
use dnd_core::api::*;
use dnd_core::expr::{self, Env};
use dnd_core::{Character, Rng, Sheet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Connect,
    /// The characters being built on this device.
    Characters,
    Pick,
    /// Reading about backgrounds, races, classes, feats and spells.
    Browse,
    Create,
    Sheet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Stats,
    Combat,
    Spells,
    Items,
    Persona,
    Notes,
    Party,
    Dice,
    Settings,
}

impl Tab {
    pub const ALL: [Tab; 9] = [Tab::Stats, Tab::Combat, Tab::Spells, Tab::Items, Tab::Persona, Tab::Notes, Tab::Party, Tab::Dice, Tab::Settings];
    pub fn icon(self) -> &'static str {
        match self {
            Tab::Stats => "👤",
            Tab::Combat => "⚔",
            Tab::Spells => "✨",
            Tab::Items => "🎒",
            Tab::Notes => "📝",
            Tab::Persona => "🎭",
            Tab::Party => "🗺",
            Tab::Dice => "🎲",
            Tab::Settings => "⚙",
        }
    }
    /// Pages reached through the "More" button of the bottom bar.
    pub fn in_more(self) -> bool {
        matches!(self, Tab::Dice | Tab::Party | Tab::Notes | Tab::Settings)
    }

    pub fn label(self) -> &'static str {
        match self {
            Tab::Stats => "Sheet",
            Tab::Combat => "Combat",
            Tab::Spells => "Spells",
            Tab::Items => "Items",
            Tab::Notes => "Notes",
            Tab::Persona => "Persona",
            Tab::Party => "Map",
            Tab::Dice => "Dice",
            Tab::Settings => "Settings",
        }
    }
}

/// Standard content for the character builder, made by `build.rs`.
const BUNDLED_BUILDER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/builder.json"));

pub struct PlayerApp {
    pub store: Store,
    pub config: Config,
    pub client: Client,
    pub screen: Screen,
    pub tab: Tab,
    pub info: Option<Info>,
    pub online: bool,
    pub busy: bool,
    pub status: String,
    pub status_error: bool,
    pub status_at: Instant,
    pub characters: Vec<CharListed>,
    pub character: Option<Character>,
    pub sheet: Option<Sheet>,
    pub synced: Option<Character>,
    pub encounter: Option<PlayerEncounter>,
    pub map: Option<dnd_core::view::MapView>,
    pub map_ui: ui::map::MapUi,
    pub last_edit: Option<Instant>,
    pub last_poll: Instant,
    pub scan_results: Vec<(String, String)>,
    pub url_input: String,
    pub code_input: String,
    pub name_input: String,
    /// What the server last said about this device: name, assigned character.
    pub seat: Option<Seat>,
    /// What a character can be built from (from the server, cached on disk).
    pub builder: Option<BuilderOptions>,
    /// The same, as a library, so the builder can show real numbers.
    pub builder_lib: Option<dnd_core::Library>,
    /// the builder is still on the content packed into the app, not a DM's list
    pub builder_bundled: bool,
    /// The character being built, and the copy last written to disk.
    pub draft: Character,
    pub draft_saved: Character,
    pub draft_saved_at: Instant,
    /// The draft as last seen in the builder and when it last changed: a
    /// finished draft goes to the DM once the player pauses (`auto_send`).
    draft_seen: Character,
    draft_changed_at: Instant,
    /// What is on its way to the DM now, what the DM last took, and what
    /// it last refused (not retried until the draft changes).
    pub draft_sending: Option<Upload>,
    pub draft_sent: Option<Upload>,
    pub draft_refused: Option<Upload>,
    /// Character the builder made on the DM's server during this run: later
    /// changes in the builder update it without asking.
    pub draft_made: Option<String>,
    /// Last answer of the server's own check on the draft, run locally.
    draft_check: Option<(Upload, Option<String>)>,
    /// File of the draft above (see `Store::load_drafts`); empty until it is first saved.
    pub draft_key: String,
    /// The other characters being built on this device. The player works on
    /// one at a time (`draft`); the rest wait here, each in its own file.
    pub shelf: Vec<Parked>,
    /// Drafts the DM's server refused since the last connect: not sent again until edited.
    refused_keys: Vec<String>,
    shelf_checked: Instant,
    /// The sheet that is open was made on this device from the draft with
    /// this key; the DM's server knows nothing of it.
    pub viewing_local: Option<String>,
    /// Character pictures loaded for drawing.
    pub portraits: crate::portrait::Textures,
    /// The builder's list as the DM (or the app itself) gave it, without this device's homebrew.
    base_builder: Option<BuilderOptions>,
    /// Homebrew on this device: what was imported, what could not be read.
    pub homebrew_files: Vec<String>,
    pub homebrew_warnings: Vec<String>,
    homebrew_stamp: u64,
    homebrew_checked: Instant,
    /// Character the player tapped "Delete" on once; a second tap deletes it.
    pub delete_armed: Option<String>,
    /// The player opened their list of characters from the sheet: stay on
    /// it until they pick one or go back.
    pub browsing: bool,
    /// The app has just started: stay on the main page until the player joins
    /// a game or opens a character themselves.
    pub stay_home: bool,
    /// Browse: the list being read (None: the page of buttons), its search,
    /// the entries opened and the class the spell list is narrowed to.
    pub browse_topic: Option<crate::ui::browse::Topic>,
    pub browse_search: String,
    /// Browse hides options from one world only (Spelljammer, Ravnica...).
    pub browse_hide_settings: bool,
    pub browse_open: std::collections::BTreeSet<String>,
    pub browse_class: String,
    /// Spell level the Browse spell list is narrowed to (None: all levels).
    pub browse_level: Option<u32>,
    /// Development aid: `DND_PLAYER_BROWSE="class:wizard"` opens Browse on
    /// that list with that entry open ("" for the page of buttons).
    pub dev_browse: Option<String>,
    /// The main page's sidebar is open (name, scan, address) rather than a strip.
    pub side_open: bool,
    pub rng: Rng,
    pub dice_formula: String,
    pub dice_log: Vec<String>,
    pub ui_state: ui::UiState,
    /// What happened at the table lately, as the server tells it.
    pub table: Vec<dnd_core::TableEntry>,
    /// Normal, advantage or disadvantage for the next d20.
    pub mode: dnd_core::play::RollMode,
    /// Combatants picked as targets for attacks and spells.
    pub targets: Vec<String>,
    /// Development aid: save a picture of the window and exit.
    pub shot: crate::shot::Shot,
    /// a finger left the screen last frame; see `raw_input_hook`
    pointer_gone_pending: bool,
    /// Saved game the player tapped "Forget" on once (server address, campaign); a second tap deletes it.
    pub forget_armed: Option<(String, String)>,
    /// Tab to open on once the sheet is there (development aid).
    pub start_tab: Option<Tab>,
    /// Development aid: `DND_PLAYER_CREATE="species,class,background[,level]"`
    /// opens the builder with those picks (for screenshots).
    pub dev_create: Option<String>,
}

const EDIT_DEBOUNCE: Duration = Duration::from_millis(700);

/// How long the player must leave the builder alone before a finished
/// character is sent: long enough not to send every letter of a name.
const SEND_PAUSE: Duration = Duration::from_secs(3);

/// A draft as it is uploaded: the character without the builder's own
/// notes, and the starting-equipment choices.
/// A draft as the server gets it: the character, its starting-equipment
/// choice per line, and the weapon picked for each "a martial weapon".
pub type Upload = (Character, Vec<usize>, Vec<String>);

/// A character being built that is not the one open in the builder.
pub struct Parked {
    pub key: String,
    pub draft: Character,
    /// Why the DM's server would refuse it (None inside: it would not);
    /// worked out when first asked and again when the content changes.
    problem: Option<Option<String>>,
}

/// One line of the list of characters on this device.
pub struct LocalRow {
    pub key: String,
    pub name: String,
    /// What is missing before it has a sheet; None when it is ready.
    pub problem: Option<String>,
    /// Picks still open ("2 skill(s)"); it has a sheet without them.
    pub open: Vec<String>,
    /// This is the draft the builder opens on.
    pub active: bool,
    /// The game the player assigned it to (its campaign, or the DM's address); None: this device only.
    pub game: Option<String>,
    /// The DM's copy of it, once the DM has it.
    pub dm_id: Option<String>,
    /// Assigned to the game this device is joined to.
    pub here: bool,
}

/// The character is assigned to this game (DM address, campaign). A campaign
/// not known yet on either side matches any at that address.
fn assigned_to(d: &Character, game: &Option<(String, String)>) -> bool {
    match (crate::ui::create::assigned_game(d), game) {
        (Some((url, campaign)), Some((here, here_campaign))) => url == *here && (campaign.is_empty() || here_campaign.is_empty() || campaign == *here_campaign),
        _ => false,
    }
}

/// What a character can be exported as, for printing (or saving as PDF).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportKind {
    /// The character sheet.
    Sheet,
    /// The sheet, then every feature and spell in full.
    CheatSheet,
    /// A stat block in the style of the SRD's monsters.
    StatBlock,
}

/// Which character to export: one on this device (by its key), or one the
/// DM has (by its id; this device keeps a copy of each sheet it has opened).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportWhat {
    Local(String),
    Dm(String),
}

/// The game a character is assigned to, for people: its campaign, or the DM's address.
fn game_label(d: &Character) -> Option<String> {
    crate::ui::create::assigned_game(d).map(|(url, campaign)| if campaign.is_empty() { url } else { campaign })
}

/// A draft with nothing chosen yet is not worth keeping.
fn is_blank(d: &Character) -> bool {
    d.name.trim().is_empty() && d.species.is_empty() && d.classes.iter().all(|c| c.class.is_empty()) && d.background.is_empty()
}

impl PlayerApp {
    pub fn new(cc: &eframe::CreationContext<'_>, data_dir: PathBuf) -> Self {
        Self::with_context(&cc.egui_ctx, data_dir)
    }

    pub fn with_context(egui_ctx: &egui::Context, data_dir: PathBuf) -> Self {
        theme::apply(egui_ctx);
        let mut store = Store::new(data_dir);
        let mut config = store.load_config();
        // carry on in the game this device was last in
        if config.games.iter().any(|g| g.server_url == config.server_url && g.campaign == config.campaign) {
            store.set_scope(&crate::store::game_key(&config.server_url, &config.campaign));
        }
        if config.device_id.is_empty() {
            config.device_id = crate::store::new_device_id();
            store.save_config(&config);
        }
        egui_ctx.set_zoom_factor(config.zoom.clamp(0.7, 1.8));
        dnd_mapview::help::set_touch(true);
        dnd_mapview::help::set_enabled(config.show_help);
        let client = Client::spawn(egui_ctx.clone());
        let mut app = Self {
            url_input: config.server_url.clone(),
            code_input: config.join_code.clone(),
            name_input: config.player_name.clone(),
            seat: None,
            builder: None,
            builder_lib: None,
            builder_bundled: false,
            draft: Character::default(),
            draft_saved: Character::default(),
            draft_saved_at: Instant::now(),
            draft_seen: Character::default(),
            draft_changed_at: Instant::now(),
            draft_sending: None,
            draft_sent: None,
            draft_refused: None,
            draft_made: None,
            draft_check: None,
            draft_key: String::new(),
            shelf: Vec::new(),
            refused_keys: Vec::new(),
            shelf_checked: Instant::now(),
            viewing_local: None,
            portraits: Default::default(),
            base_builder: None,
            homebrew_files: Vec::new(),
            homebrew_warnings: Vec::new(),
            homebrew_stamp: 0,
            homebrew_checked: Instant::now(),
            delete_armed: None,
            browsing: false,
            browse_topic: None,
            browse_search: String::new(),
            browse_hide_settings: false,
            browse_open: Default::default(),
            browse_class: String::new(),
            browse_level: None,
            stay_home: false,
            side_open: std::env::var("DND_PLAYER_SIDE").is_ok(),
            store,
            config,
            client,
            screen: Screen::Connect,
            tab: Tab::Stats,
            info: None,
            online: false,
            busy: false,
            status: String::new(),
            status_error: false,
            status_at: Instant::now(),
            characters: Vec::new(),
            character: None,
            sheet: None,
            synced: None,
            encounter: None,
            map: None,
            map_ui: Default::default(),
            last_edit: None,
            last_poll: Instant::now(),
            scan_results: Vec::new(),
            rng: Rng::from_time(),
            dice_formula: "1d20".into(),
            dice_log: Vec::new(),
            // DND_PLAYER_CREATE_TAB=race opens the builder on that tab (screenshots)
            ui_state: ui::UiState { create_tab: std::env::var("DND_PLAYER_CREATE_TAB").ok().and_then(|t| ui::create::CreateTab::from_name(&t)).unwrap_or_default(), ..Default::default() },
            table: Vec::new(),
            mode: Default::default(),
            targets: std::env::var("DND_PLAYER_TARGET").ok().into_iter().collect(),
            shot: crate::shot::Shot::from_env(),
            pointer_gone_pending: false,
            forget_armed: None,
            dev_create: std::env::var("DND_PLAYER_CREATE").ok(),
            dev_browse: std::env::var("DND_PLAYER_BROWSE").ok(),
            start_tab: std::env::var("DND_PLAYER_TAB").ok().and_then(|t| Tab::ALL.into_iter().find(|x| x.label().eq_ignore_ascii_case(&t) || (*x == Tab::Stats && t.eq_ignore_ascii_case("stats")))),
        };
        // the list a DM sent last time, or else the standard content packed into the app
        match app.store.load_builder() {
            Some(o) => app.set_builder(o),
            None => match serde_json::from_slice::<BuilderOptions>(BUNDLED_BUILDER) {
                Ok(o) => {
                    app.set_builder(o);
                    app.builder_bundled = true;
                }
                Err(e) => log::error!("built-in content does not load: {e}"),
            },
        }
        // the characters being built: the one worked on last opens in the builder, the rest wait
        let mut drafts = app.store.load_drafts();
        if let Some(i) = drafts.iter().position(|(k, _)| *k == app.config.draft_key).or(drafts.len().checked_sub(1)) {
            let (key, d) = drafts.remove(i);
            app.draft_key = key;
            app.draft = d.clone();
            app.draft_saved = d;
        }
        app.shelf = drafts.into_iter().map(|(key, draft)| Parked { key, draft, problem: None }).collect();
        // the last character, ready for the main page's "Previous character" button:
        // one made on this device if that was open last, else the copy of the DM's
        let last_local = app.config.last_local.clone();
        if last_local.is_empty() || !app.set_local(&last_local) {
            app.config.last_local.clear();
            if !app.config.character_id.is_empty() {
                if let Some((c, s)) = app.store.load_cached(&app.config.character_id) {
                    app.character = Some(c.clone());
                    app.synced = Some(c);
                    app.sheet = Some(s);
                }
            }
        }
        if !app.config.server_url.is_empty() && !app.config.player_name.trim().is_empty() {
            app.connect();
        }
        // the app opens on the main page (a development start on a given tab goes to the sheet)
        if app.start_tab.is_some() && app.sheet.is_some() {
            app.screen = Screen::Sheet;
        } else if app.start_tab.is_none() {
            app.stay_home = true;
        }
        // (with a start tab and no copy yet, the sheet opens when the DM answers)
        app
    }

    /// Back to the main page (make a character, your characters, browse, your
    /// games), and stay there: the app doesn't open the sheet again by itself,
    /// not even when it reconnects, until the player joins or opens it.
    pub fn go_home(&mut self) {
        self.flush_edits(true);
        self.stay_home = true;
        self.browsing = false;
        self.screen = Screen::Connect;
    }

    /// On the main page or the list of characters reached from it: screens the
    /// app does not leave by itself.
    pub fn at_home(&self) -> bool {
        matches!(self.screen, Screen::Connect | Screen::Characters | Screen::Browse)
    }

    pub fn set_status(&mut self, text: impl Into<String>, error: bool) {
        self.status = text.into();
        self.status_error = error;
        self.status_at = Instant::now();
    }

    fn connect_cmd(&self) -> Cmd {
        Cmd::Connect {
            url: self.config.server_url.clone(),
            code: self.config.join_code.clone(),
            device_id: self.config.device_id.clone(),
            name: self.config.player_name.clone(),
        }
    }

    pub fn connect(&mut self) {
        self.stay_home = false;
        let name = self.name_input.trim().to_string();
        if name.is_empty() {
            self.set_status("Type your name first so the DM knows whose device this is", true);
            return;
        }
        self.name_input = name.clone();
        self.config.player_name = name;
        let url = crate::client::normalize_url(&self.url_input);
        self.url_input = url.clone();
        if url != self.config.server_url {
            // another server: which campaign it runs is not known until it answers
            self.config.campaign.clear();
        }
        self.config.server_url = url.clone();
        self.config.join_code = self.code_input.clone();
        if !self.config.recent_servers.contains(&url) {
            self.config.recent_servers.insert(0, url.clone());
            self.config.recent_servers.truncate(5);
        }
        self.persist();
        let _ = self.client.tx.send(self.connect_cmd());
    }

    /// Write the config, first noting the current character, name and join
    /// code in the saved game this device is in.
    pub fn persist(&mut self) {
        self.config.draft_key = self.draft_key.clone();
        let (url, campaign) = (self.config.server_url.clone(), self.config.campaign.clone());
        if !campaign.is_empty() {
            let seat_name = self.seat.as_ref().filter(|s| s.character.as_deref() == Some(self.config.character_id.as_str())).map(|s| s.character_name.clone());
            let sheet_name = self.character.as_ref().filter(|c| c.id == self.config.character_id).map(|c| c.name.clone());
            if let Some(g) = self.config.games.iter_mut().find(|g| g.server_url == url && g.campaign == campaign) {
                g.join_code = self.config.join_code.clone();
                g.player_name = self.config.player_name.clone();
                if g.character_id != self.config.character_id {
                    g.character_id = self.config.character_id.clone();
                    g.character_name.clear();
                }
                if let Some(n) = seat_name.or(sheet_name).filter(|n| !n.is_empty()) {
                    g.character_name = n;
                }
            }
        }
        self.store.save_config(&self.config);
    }

    /// The server answered and runs `campaign`: switch to the saved game for
    /// this server and campaign, making one the first time.
    fn enter_game(&mut self, campaign: &str) {
        let url = self.config.server_url.clone();
        let key = crate::store::game_key(&url, campaign);
        let known = self.config.games.iter().position(|g| g.server_url == url && g.campaign == campaign);
        let idx = match known {
            Some(i) => i,
            None => {
                // the one game of a version that kept no list keeps its character
                let inherited = if self.config.games.is_empty() { self.config.character_id.clone() } else { String::new() };
                self.config.games.push(crate::store::Game { server_url: url.clone(), campaign: campaign.to_string(), character_id: inherited, ..Default::default() });
                self.config.games.len() - 1
            }
        };
        self.config.games[idx].last_used = crate::store::now_secs();
        let switched = self.store.scope != key || self.config.campaign != campaign;
        self.config.campaign = campaign.to_string();
        if switched {
            self.store.set_scope(&key);
            self.config.character_id = self.config.games[idx].character_id.clone();
            self.show_cached_character();
            if let Some(o) = self.store.load_builder() {
                self.set_builder(o);
                self.builder_bundled = false;
            }
        }
        self.persist();
    }

    /// Show the offline copy of `config.character_id` in the current game,
    /// or nothing when there is none; never another game's character.
    fn show_cached_character(&mut self) {
        let id = self.config.character_id.clone();
        if self.viewing_local.is_none() && self.character.as_ref().map(|c| c.id == id).unwrap_or(false) && !id.is_empty() && self.sheet.is_some() {
            return;
        }
        self.viewing_local = None;
        self.config.last_local.clear();
        self.last_edit = None;
        self.encounter = None;
        self.map = None;
        self.targets.clear();
        match self.store.load_cached(&id) {
            Some((c, s)) => {
                self.character = Some(c.clone());
                self.synced = Some(c);
                self.sheet = Some(s);
            }
            None => {
                self.character = None;
                self.synced = None;
                self.sheet = None;
            }
        }
    }

    /// The character this device plays in the game it was last in, by name,
    /// when there is one to open.
    pub fn dm_character(&self) -> Option<String> {
        if self.config.character_id.is_empty() {
            return None;
        }
        let at_hand = self.character.as_ref().filter(|c| self.viewing_local.is_none() && c.id == self.config.character_id).map(|c| c.name.clone());
        let game = self.config.games.iter().find(|g| g.server_url == self.config.server_url && g.campaign == self.config.campaign);
        at_hand.or(game.map(|g| g.character_name.clone()).filter(|n| !n.is_empty())).or(Some(self.config.character_id.clone()))
    }

    /// Open that character's sheet: fresh from the DM when connected, else
    /// the copy kept on this device.
    pub fn open_dm_character(&mut self) {
        self.stay_home = false;
        let id = self.config.character_id.clone();
        if self.online {
            self.open_character(&id);
            return;
        }
        self.show_cached_character();
        if self.character.is_some() {
            self.persist();
            self.screen = Screen::Sheet;
            self.tab = Tab::Stats;
        } else {
            self.set_status("No copy of that character on this device yet", true);
        }
    }

    /// Saved games, most recently used first.
    pub fn games_sorted(&self) -> Vec<crate::store::Game> {
        let mut g = self.config.games.clone();
        g.sort_by(|a, b| b.last_used.cmp(&a.last_used));
        g
    }

    /// Make a saved game the current one (address, name, join code, character).
    fn select_game(&mut self, game: &crate::store::Game) {
        self.flush_edits(true);
        self.seat = None;
        self.online = false;
        self.info = None;
        self.config.server_url = game.server_url.clone();
        self.config.campaign = game.campaign.clone();
        self.config.join_code = game.join_code.clone();
        self.config.character_id = game.character_id.clone();
        self.url_input = game.server_url.clone();
        self.code_input = game.join_code.clone();
        if !game.player_name.is_empty() {
            self.name_input = game.player_name.clone();
        }
        self.store.set_scope(&game.key());
        self.show_cached_character();
        if let Some(o) = self.store.load_builder() {
            self.set_builder(o);
            self.builder_bundled = false;
        }
    }

    /// Connect to a saved game.
    pub fn join_game(&mut self, game: &crate::store::Game) {
        self.select_game(game);
        self.connect();
    }

    /// Open a saved game's character from the copy on this device, without the server.
    pub fn open_game_offline(&mut self, game: &crate::store::Game) {
        self.select_game(game);
        self.config.player_name = self.name_input.trim().to_string();
        self.persist();
        if self.character.is_some() {
            self.screen = Screen::Sheet;
            self.tab = Tab::Stats;
        } else {
            self.set_status("No copy of that character on this device yet", true);
        }
    }

    /// Remove a saved game and its offline files from this device.
    pub fn forget_game(&mut self, game: &crate::store::Game) {
        self.config.games.retain(|g| !(g.server_url == game.server_url && g.campaign == game.campaign));
        self.store.forget_game(&game.key());
        if self.config.server_url == game.server_url && self.config.campaign == game.campaign {
            self.config.campaign.clear();
            self.config.character_id.clear();
            self.store.scope.clear();
            self.character = None;
            self.synced = None;
            self.sheet = None;
            self.seat = None;
        }
        self.store.save_config(&self.config);
    }

    /// Ask the server for a character (pick screen, when the DM allows it).
    pub fn claim_character(&mut self, id: &str) {
        let _ = self.client.tx.send(Cmd::Claim(id.to_string()));
    }

    /// Open the list of this player's characters (and the draft) from the sheet.
    pub fn show_my_characters(&mut self) {
        self.browsing = true;
        self.screen = Screen::Pick;
        let _ = self.client.tx.send(Cmd::Refresh);
    }

    /// Every character of this player in the game, as the server last said.
    pub fn my_characters(&self) -> Vec<dnd_core::api::CharListed> {
        self.seat.as_ref().map(|s| s.mine.clone()).unwrap_or_default()
    }

    /// True when the player may choose from the list themselves.
    pub fn can_choose(&self) -> bool {
        self.seat.as_ref().map(|s| s.can_choose).unwrap_or(false)
    }

    /// Use this list of species, classes... in the builder, with the homebrew
    /// on this device added to it.
    fn set_builder(&mut self, o: BuilderOptions) {
        let dir = self.store.homebrew_dir();
        let (merged, warnings) = crate::homebrew::merge(&o, &dir);
        self.homebrew_files = crate::homebrew::list(&dir);
        self.homebrew_warnings = warnings;
        self.homebrew_stamp = crate::homebrew::stamp(&dir);
        self.base_builder = Some(o);
        self.builder_lib = Some(dnd_core::builder::library_from_options(&merged));
        self.builder = Some(merged);
        // what a draft is missing depends on the content
        self.draft_check = None;
        for p in &mut self.shelf {
            p.problem = None;
        }
    }

    /// Read the homebrew folder again (files were added or removed).
    pub fn reload_homebrew(&mut self) {
        if let Some(o) = self.base_builder.take() {
            self.set_builder(o);
        }
    }

    /// Called now and then: picks up homebrew files as they arrive in the folder.
    fn watch_homebrew(&mut self) {
        if self.homebrew_checked.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.homebrew_checked = Instant::now();
        if crate::homebrew::stamp(&self.store.homebrew_dir()) != self.homebrew_stamp {
            self.reload_homebrew();
            let n = self.homebrew_files.len();
            self.set_status(format!("Homebrew: {n} file(s) or folder(s) on this device"), false);
        }
    }

    /// Copy files or folders (dropped on the window) into the homebrew folder.
    pub fn import_homebrew(&mut self, paths: &[PathBuf]) {
        let dir = self.store.homebrew_dir();
        let mut n = 0;
        for p in paths {
            match crate::homebrew::import(&dir, p) {
                Ok(k) => n += k,
                Err(e) => self.set_status(format!("Could not import {}: {e}", p.display()), true),
            }
        }
        if n > 0 {
            self.reload_homebrew();
            self.set_status(format!("Imported {n} homebrew file(s)"), false);
        }
    }

    pub fn remove_homebrew(&mut self, name: &str) {
        crate::homebrew::remove(&self.store.homebrew_dir(), name);
        self.reload_homebrew();
    }

    /// The "Import homebrew files" button. On a phone this asks Android for
    /// its file picker (the activity watches for the request file and copies
    /// what the player picks into the homebrew folder); on a computer it
    /// opens the folder, and files can also be dropped on the window.
    pub fn ask_for_homebrew(&mut self) {
        let dir = self.store.homebrew_dir();
        let _ = std::fs::create_dir_all(&dir);
        #[cfg(target_os = "android")]
        {
            let _ = std::fs::write(self.store.dir.join("import.request"), b"homebrew");
        }
        #[cfg(not(target_os = "android"))]
        {
            if open::that(&dir).is_err() {
                self.set_status(format!("Put the files in {}", dir.display()), false);
            }
        }
    }

    /// The draft key of the character being built, made now if it has none
    /// yet (so a picture can be kept beside it before it is first saved).
    pub fn draft_key_now(&mut self) -> String {
        if self.draft_key.is_empty() {
            self.draft_key = self.store.new_draft_key();
            self.config.draft_key = self.draft_key.clone();
            self.store.save_config(&self.config);
        }
        self.draft_key.clone()
    }

    /// The character being built has no key until it is first saved: a
    /// picture for it (`Draft("")`) makes its key now.
    fn resolve_owner(&mut self, who: &crate::portrait::Owner) -> crate::portrait::Owner {
        match who {
            crate::portrait::Owner::Draft(k) if k.is_empty() => crate::portrait::Owner::Draft(self.draft_key_now()),
            w => w.clone(),
        }
    }

    /// Where the picture of `who` is kept on this device.
    pub fn portrait_path(&self, who: &crate::portrait::Owner) -> PathBuf {
        crate::portrait::path(&self.store.dir, who)
    }

    /// Whose picture the open sheet shows: the character built here it came
    /// from (or that was sent from here to the DM), else the DM's own.
    pub fn sheet_portrait_owner(&self) -> Option<crate::portrait::Owner> {
        use crate::portrait::Owner;
        if let Some(key) = &self.viewing_local {
            return Some(Owner::Draft(key.clone()));
        }
        let id = self.character.as_ref().map(|c| c.id.clone()).filter(|id| !id.is_empty())?;
        let linked = std::iter::once((&self.draft_key, &self.draft))
            .chain(self.shelf.iter().map(|p| (&p.key, &p.draft)))
            .find(|(k, d)| !k.is_empty() && crate::ui::create::rebuilds(d).as_deref() == Some(id.as_str()))
            .map(|(k, _)| Owner::Draft(k.clone()));
        Some(linked.unwrap_or(Owner::Dm(id)))
    }

    /// The picture of `who`, ready to draw, if it has one.
    pub fn portrait(&mut self, ctx: &egui::Context, who: &crate::portrait::Owner) -> Option<egui::TextureHandle> {
        if matches!(who, crate::portrait::Owner::Draft(k) if k.is_empty()) {
            return None;
        }
        let path = self.portrait_path(who);
        self.portraits.get(ctx, &path)
    }

    /// The "Choose picture" button. On a phone this asks Android for its
    /// photo picker (the activity watches for the request file, makes the
    /// picture small and saves it where `portrait_path` says); on a computer
    /// a picture file is dropped on the window instead.
    pub fn ask_for_portrait(&mut self, who: &crate::portrait::Owner) {
        let who = self.resolve_owner(who);
        let to = self.portrait_path(&who);
        let _ = std::fs::create_dir_all(crate::portrait::dir(&self.store.dir));
        #[cfg(target_os = "android")]
        {
            let _ = std::fs::write(self.store.dir.join("portrait.request"), to.display().to_string());
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = to;
            self.set_status("Drop a picture file (JPEG, PNG or WebP) on this window", false);
        }
    }

    /// Keep a picture file (dropped on the window) as `who`'s picture.
    pub fn import_portrait(&mut self, from: &Path, who: &crate::portrait::Owner) {
        let who = self.resolve_owner(who);
        let to = self.portrait_path(&who);
        match crate::portrait::import(from, &to) {
            Ok(()) => self.set_status("Picture added", false),
            Err(e) => self.set_status(format!("Could not use {}: {e}", from.display()), true),
        }
    }

    /// Take away `who`'s picture.
    pub fn remove_portrait(&mut self, who: &crate::portrait::Owner) {
        let _ = std::fs::remove_file(self.portrait_path(who));
    }

    /// True when the server would accept a character from this device now.
    pub fn can_create(&self) -> bool {
        self.online && self.seat.as_ref().map(|s| s.can_create).unwrap_or(false)
    }

    pub fn game_live(&self) -> bool {
        self.seat.as_ref().map(|s| s.game_live).unwrap_or(false)
    }

    /// Open the character builder, starting a fresh draft if there is none.
    pub fn open_builder(&mut self) {
        if self.draft.ability_method.is_empty() {
            self.draft = Character::default();
            self.draft.ability_method = "standard_array".into();
            if let Some(o) = &self.builder {
                for (k, v) in dnd_core::ABILITY_KEYS.iter().zip(o.rules.standard_array.iter()) {
                    self.draft.base_abilities.set(k, *v);
                }
            }
        }
        self.screen = Screen::Create;
    }

    pub fn save_draft(&mut self) {
        if self.draft != self.draft_saved && !self.draft.ability_method.is_empty() {
            if self.draft_key.is_empty() {
                self.draft_key = self.store.new_draft_key();
                self.config.draft_key = self.draft_key.clone();
                self.store.save_config(&self.config);
            }
            self.store.save_draft(&self.draft_key, &self.draft);
            self.draft_saved = self.draft.clone();
        }
        self.draft_saved_at = Instant::now();
    }

    /// Assign one of the characters on this device to a game, or (None) keep
    /// it on this device only. An assigned character goes to that DM once it
    /// is finished and the device is joined to that game.
    pub fn assign_game(&mut self, key: &str, game: Option<(String, String)>) {
        let game = game.as_ref().map(|(u, c)| (u.as_str(), c.as_str()));
        if key == self.draft_key {
            crate::ui::create::set_assigned_game(&mut self.draft, game);
            self.save_draft();
        } else if let Some(p) = self.shelf.iter_mut().find(|p| p.key == key) {
            crate::ui::create::set_assigned_game(&mut p.draft, game);
            self.store.save_draft(key, &p.draft);
        }
        self.refused_keys.retain(|k| k != key);
        // the next one to go is looked for straight away
        self.shelf_checked = Instant::now().checked_sub(Duration::from_secs(1)).unwrap_or_else(Instant::now);
        self.persist();
    }

    /// The sheet of a character to export: the DM's copy kept on this device
    /// when there is one (it has what happened at the table), else the sheet
    /// worked out here from the character built on this device.
    fn export_sheet(&self, what: &ExportWhat, lib: &dnd_core::Library) -> Result<dnd_core::Sheet, String> {
        self.export_parts(what, lib).map(|(_, s)| s)
    }

    /// The same, with the character the sheet was worked out from (it has
    /// what the sheet leaves out: personality, ideals, bonds, flaws, backstory).
    fn export_parts(&self, what: &ExportWhat, lib: &dnd_core::Library) -> Result<(Character, dnd_core::Sheet), String> {
        match what {
            ExportWhat::Dm(id) => self.store.load_cached(id).ok_or_else(|| "Open its sheet once while connected to the DM, so this phone has a copy to export".to_string()),
            ExportWhat::Local(key) => {
                let draft = if *key == self.draft_key && !key.is_empty() { Some(self.draft.clone()) } else { self.shelf.iter().find(|p| p.key == *key).map(|p| p.draft.clone()) };
                let draft = draft.ok_or("That character isn't on this device any more")?;
                if let Some(kept) = crate::ui::create::rebuilds(&draft).and_then(|id| self.store.load_cached(&id)) {
                    return Ok(kept);
                }
                let ch = self.prepared(lib, &Self::form_of(&draft)).map_err(|e| format!("Not finished yet: {e}"))?;
                let sheet = dnd_core::derive(&ch, lib);
                Ok((ch, sheet))
            }
        }
    }

    /// Export a character for printing: the page is written to this device,
    /// then opened in the browser (desktop) or in Android's print screen,
    /// which can also save it as a PDF.
    pub fn export_character(&mut self, what: &ExportWhat, kind: ExportKind) {
        let lib = self.builder_lib.take();
        let empty = dnd_core::Library::new();
        let l = lib.as_ref().unwrap_or(&empty);
        let made = self.export_sheet(what, l).map(|s| {
            let html = match kind {
                ExportKind::Sheet => dnd_core::export::character_sheet_html(&s, l),
                ExportKind::CheatSheet => dnd_core::export::sheet_with_cheat_sheet_html(&s, l),
                ExportKind::StatBlock => dnd_core::export::stat_block_html(&s, l),
            };
            (s, html)
        });
        self.builder_lib = lib;
        let (s, html) = match made {
            Ok(x) => x,
            Err(e) => return self.set_status(e, true),
        };
        let suffix = match kind {
            ExportKind::Sheet => "sheet",
            ExportKind::CheatSheet => "sheet_and_cheat_sheet",
            ExportKind::StatBlock => "stat_block",
        };
        let base = Character::slug(&s.name);
        let dir = self.store.dir.join("exports");
        let path = dir.join(format!("{}_{suffix}.html", if base.is_empty() { "character" } else { &base }));
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, html)) {
            return self.set_status(format!("Couldn't write the export: {e}"), true);
        }
        #[cfg(target_os = "android")]
        {
            // MainActivity looks for this file and opens Android's print screen on the page
            match std::fs::write(self.store.dir.join("print.request"), path.to_string_lossy().as_bytes()) {
                Ok(()) => self.set_status("Opening the print screen: print it, or choose Save as PDF", false),
                Err(e) => self.set_status(format!("Couldn't open the print screen: {e}"), true),
            }
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = open::that(&path);
            self.set_status(format!("Opened in your browser: print it from there, or save it as a PDF ({})", path.display()), false);
        }
    }

    /// The fillable PDF character sheet to fill in. It is not part of the
    /// app, so it is looked for in this app's data folder (and, on a
    /// computer, beside the app); failing that it is fetched from the DM's
    /// server, which hands out the one kept beside the DM app, and kept in
    /// the data folder for next time.
    fn pdf_template(&self) -> Result<Vec<u8>, String> {
        let name = dnd_core::pdf_sheet::TEMPLATE_FILE;
        #[allow(unused_mut)]
        let mut dirs = vec![self.store.dir.clone()];
        #[cfg(not(target_os = "android"))]
        {
            dirs.extend(std::env::current_dir().ok());
            let mut dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf()));
            while let Some(d) = dir {
                dir = d.parent().map(|p| p.to_path_buf());
                dirs.push(d);
            }
        }
        if let Some(path) = dnd_core::pdf_sheet::find_template(&dirs) {
            return std::fs::read(&path).map_err(|e| format!("Couldn't read {}: {e}", path.display()));
        }
        let missing = format!("The PDF sheet isn't on this device yet. Connect to the DM once (the DM keeps {name} beside the DM app), or put that file in {}", self.store.dir.display());
        if self.config.server_url.is_empty() {
            return Err(missing);
        }
        let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(3)).timeout(Duration::from_secs(20)).build();
        let resp = agent.get(&format!("{}/api/player/sheet-template.pdf", self.config.server_url.trim_end_matches('/'))).call().map_err(|_| missing.clone())?;
        let mut pdf: Vec<u8> = Vec::new();
        // a character sheet is well under a megabyte; nothing much bigger is taken
        std::io::Read::read_to_end(&mut std::io::Read::take(resp.into_reader(), 32 * 1024 * 1024), &mut pdf).map_err(|_| missing.clone())?;
        if !pdf.starts_with(b"%PDF") {
            return Err(missing);
        }
        let _ = std::fs::write(self.store.dir.join(name), &pdf);
        Ok(pdf)
    }

    /// Export a character on the fillable PDF character sheet: its form
    /// fields are filled in, the file is written to this device, then opened
    /// in the PDF viewer (desktop) or in Android's print screen.
    pub fn export_pdf_sheet(&mut self, what: &ExportWhat) {
        let template = match self.pdf_template() {
            Ok(t) => t,
            Err(e) => return self.set_status(e, true),
        };
        let lib = self.builder_lib.take();
        let empty = dnd_core::Library::new();
        let l = lib.as_ref().unwrap_or(&empty);
        let made = self.export_parts(what, l).and_then(|(ch, s)| dnd_core::pdf_sheet::fill(&template, &s, Some(&ch), l).map(|f| (s, f)));
        self.builder_lib = lib;
        let (s, filled) = match made {
            Ok(x) => x,
            Err(e) => return self.set_status(e, true),
        };
        let base = Character::slug(&s.name);
        let dir = self.store.dir.join("exports");
        let path = dir.join(format!("{}_sheet.pdf", if base.is_empty() { "character" } else { &base }));
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, &filled.pdf)) {
            return self.set_status(format!("Couldn't write the PDF: {e} (is it still open in a viewer?)"), true);
        }
        let short = if filled.left_out.is_empty() { String::new() } else { format!(" The sheet had no room for {}.", filled.left_out.join("; ")) };
        #[cfg(target_os = "android")]
        {
            // MainActivity looks for this file and opens Android's print screen on the PDF
            match std::fs::write(self.store.dir.join("print.request"), path.to_string_lossy().as_bytes()) {
                Ok(()) => self.set_status(format!("Opening the print screen: print it, or choose Save as PDF.{short}"), false),
                Err(e) => self.set_status(format!("Couldn't open the print screen: {e}"), true),
            }
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = open::that(&path);
            self.set_status(format!("Filled the PDF sheet: {}.{short}", path.display()), false);
        }
    }

    /// Throw away the draft open in the builder (the others stay).
    pub fn discard_draft(&mut self) {
        if !self.draft_key.is_empty() {
            self.store.clear_draft(&self.draft_key);
            self.forget_local(&self.draft_key.clone());
            self.draft_key.clear();
        }
        self.draft = Character::default();
        self.draft_saved = Character::default();
        self.draft_sent = None;
    }

    /// A draft is gone: nothing may point at it any more.
    fn forget_local(&mut self, key: &str) {
        self.refused_keys.retain(|k| k != key);
        if self.config.last_local == key {
            self.config.last_local.clear();
        }
        if self.viewing_local.as_deref() == Some(key) {
            self.viewing_local = None;
            self.character = None;
            self.synced = None;
            self.sheet = None;
            if self.screen == Screen::Sheet {
                self.screen = Screen::Connect;
            }
        }
    }

    /// Put the draft open in the builder with the others, leaving the builder
    /// empty. False while it is on its way to the DM (try again in a moment).
    fn park_draft(&mut self) -> bool {
        if self.draft_sending.is_some() {
            return false;
        }
        if is_blank(&self.draft) {
            self.discard_draft();
        } else {
            self.save_draft();
            let draft = std::mem::take(&mut self.draft);
            self.shelf.push(Parked { key: std::mem::take(&mut self.draft_key), draft, problem: None });
            self.shelf.sort_by(|a, b| a.key.cmp(&b.key));
        }
        self.draft_saved = Character::default();
        self.draft_sent = None;
        self.draft_made = None;
        self.draft_refused = None;
        self.draft_check = None;
        true
    }

    /// Take a waiting draft into the builder's place (which must be empty).
    fn unpark(&mut self, key: &str) -> bool {
        let Some(i) = self.shelf.iter().position(|p| p.key == key) else { return false };
        let p = self.shelf.remove(i);
        self.draft_key = p.key;
        self.draft_saved = p.draft.clone();
        self.draft = p.draft;
        true
    }

    /// "Create character": the builder on a new character; the one that was
    /// being built waits with the others.
    pub fn new_character(&mut self) {
        if self.park_draft() {
            self.open_builder();
        }
    }

    /// Open the builder on one of the characters being built.
    pub fn edit_draft(&mut self, key: &str) {
        if key != self.draft_key {
            if !self.park_draft() || !self.unpark(key) {
                return;
            }
            self.refused_keys.retain(|k| k != key);
            self.persist();
        }
        self.open_builder();
    }

    /// Delete one of the characters being built from this device.
    pub fn delete_draft(&mut self, key: &str) {
        if key == self.draft_key {
            if self.draft_sending.is_none() {
                self.discard_draft();
            }
        } else if let Some(i) = self.shelf.iter().position(|p| p.key == key) {
            self.shelf.remove(i);
            self.store.clear_draft(key);
            self.forget_local(key);
        }
        self.persist();
    }

    /// Every character being built on this device, in the order they were
    /// started, with what each still needs.
    pub fn local_rows(&mut self) -> Vec<LocalRow> {
        let name = |d: &Character| if d.name.trim().is_empty() { "No name yet".to_string() } else { d.name.trim().to_string() };
        let lib = self.builder_lib.take();
        let missing = || Some("the content isn't on this device yet".to_string());
        let mut rows = Vec::new();
        for i in 0..self.shelf.len() {
            if self.shelf[i].problem.is_none() {
                let p = match &lib {
                    Some(lib) => self.problem_of(lib, &self.shelf[i].draft),
                    None => missing(),
                };
                self.shelf[i].problem = Some(p);
            }
            let p = &self.shelf[i];
            rows.push(LocalRow { key: p.key.clone(), name: name(&p.draft), problem: p.problem.clone().flatten(), open: crate::ui::create::open_picks(&p.draft), active: false, game: game_label(&p.draft), dm_id: crate::ui::create::rebuilds(&p.draft), here: assigned_to(&p.draft, &self.current_game()) });
        }
        if !self.draft.ability_method.is_empty() && !is_blank(&self.draft) {
            if self.draft_key.is_empty() {
                self.save_draft();
            }
            let problem = match &lib {
                Some(lib) => self.draft_problem_with(lib),
                None => missing(),
            };
            rows.push(LocalRow { key: self.draft_key.clone(), name: name(&self.draft), problem, open: crate::ui::create::open_picks(&self.draft), active: true, game: game_label(&self.draft), dm_id: crate::ui::create::rebuilds(&self.draft), here: assigned_to(&self.draft, &self.current_game()) });
        }
        self.builder_lib = lib;
        rows.sort_by(|a, b| a.key.cmp(&b.key));
        rows
    }

    /// The DM's server refused this draft since the last connect.
    pub fn was_refused(&self, key: &str) -> bool {
        self.refused_keys.iter().any(|k| k == key)
    }

    /// A draft as the server gets it.
    fn form_of(draft: &Character) -> Upload {
        let mut character = draft.clone();
        let gear = crate::ui::create::gear_choices(&character);
        let weapons = crate::ui::create::gear_weapons(&character);
        character.custom.clear();
        (character, gear, weapons)
    }

    /// The draft as the server gets it.
    pub fn upload_form(&self) -> Upload {
        Self::form_of(&self.draft)
    }

    /// The character the DM's server would make of a draft, or why it would
    /// refuse it: the server's own check, run here on the content at hand.
    fn prepared(&self, lib: &dnd_core::Library, form: &Upload) -> Result<Character, String> {
        let seat = self.seat.as_ref();
        let rolled: Vec<i32> = seat.map(|s| s.rolled.clone()).unwrap_or_default();
        let mut campaign = dnd_core::Campaign::default();
        campaign.settings.allow_rule_breaks = seat.map(|s| s.allow_rule_breaks).unwrap_or(false);
        let cx = dnd_core::builder::UploadContext { start_level: self.start_level(), rolled: &rolled, gear: &form.1, weapons: &form.2, replacing: None };
        let player = self.config.player_name.trim();
        dnd_core::builder::prepare_player_character(lib, &campaign, if player.is_empty() { "player" } else { player }, &form.0, &cx)
    }

    fn problem_of(&self, lib: &dnd_core::Library, draft: &Character) -> Option<String> {
        self.prepared(lib, &Self::form_of(draft)).err()
    }

    /// Why the DM's server would refuse the draft, or None when it would take
    /// it: the server's own check, run here on the campaign's content.
    pub fn draft_problem_with(&mut self, lib: &dnd_core::Library) -> Option<String> {
        let form = self.upload_form();
        if let Some((f, p)) = &self.draft_check {
            if *f == form {
                return p.clone();
            }
        }
        let p = self.prepared(lib, &form).err();
        self.draft_check = Some((form, p.clone()));
        p
    }

    /// Show the sheet of a character built on this device as the character at
    /// hand ("Previous character"), without opening it. False when the draft
    /// is not far enough to have a sheet.
    fn set_local(&mut self, key: &str) -> bool {
        let draft = if key == self.draft_key && !key.is_empty() { Some(self.draft.clone()) } else { self.shelf.iter().find(|p| p.key == key).map(|p| p.draft.clone()) };
        let (Some(draft), Some(lib)) = (draft, self.builder_lib.take()) else { return false };
        let made = self.prepared(&lib, &Self::form_of(&draft));
        let sheet = made.as_ref().ok().map(|c| dnd_core::sheet::derive(c, &lib).player_view());
        self.builder_lib = Some(lib);
        let (Ok(character), Some(sheet)) = (made, sheet) else { return false };
        self.synced = Some(character.clone());
        self.character = Some(character);
        self.sheet = Some(sheet);
        self.last_edit = None;
        self.encounter = None;
        self.map = None;
        self.targets.clear();
        self.viewing_local = Some(key.to_string());
        self.config.last_local = key.to_string();
        true
    }

    /// Open the sheet of a character built on this device. It is worked out
    /// here, the way the DM's server would; no connection is needed.
    pub fn view_local(&mut self, key: &str) {
        self.flush_edits(true);
        if self.set_local(key) {
            self.stay_home = false;
            self.browsing = false;
            self.persist();
            self.screen = Screen::Sheet;
            self.tab = Tab::Stats;
        } else {
            self.set_status("That character isn't far enough for a sheet yet: open it with Edit", true);
        }
    }

    /// When the DM is there and the builder is not open: bring the next
    /// waiting character that is finished into the draft's place, from where
    /// it goes to the DM like any finished draft. One after the other, every
    /// finished character on this device reaches the DM.
    fn queue_next_upload(&mut self) {
        if self.shelf.is_empty() || self.screen == Screen::Create || self.draft_sending.is_some() || self.busy {
            return;
        }
        if !self.can_create() || !self.server_keeps_all() || self.shelf_checked.elapsed() < Duration::from_millis(400) {
            return;
        }
        self.shelf_checked = Instant::now();
        // only characters the player assigned to this game go, and only once
        let game = self.current_game();
        let ready = |d: &Character| crate::ui::create::rebuilds(d).is_none() && crate::ui::create::open_picks(d).is_empty() && assigned_to(d, &game);
        // the draft in the builder's place goes first, if it can go
        if !self.draft.ability_method.is_empty() && ready(&self.draft) && !self.refused_keys.contains(&self.draft_key) {
            let form = self.upload_form();
            if self.draft_sent.as_ref() != Some(&form) && self.draft_refused.as_ref() != Some(&form) && self.draft_problem().is_none() {
                return;
            }
        }
        let Some(lib) = self.builder_lib.take() else { return };
        let next = self.shelf.iter().find(|p| !self.refused_keys.contains(&p.key) && ready(&p.draft) && self.problem_of(&lib, &p.draft).is_none()).map(|p| p.key.clone());
        self.builder_lib = Some(lib);
        if let Some(key) = next {
            if self.park_draft() && self.unpark(&key) {
                self.persist();
            }
        }
    }

    fn draft_problem(&mut self) -> Option<String> {
        let Some(lib) = self.builder_lib.take() else { return Some("the campaign's content isn't here yet".into()) };
        let p = self.draft_problem_with(&lib);
        self.builder_lib = Some(lib);
        p
    }

    /// `replace`: the player's own character this upload updates; None adds
    /// a new character and keeps the others.
    fn send_form(&mut self, form: Upload, replace: Option<String>) {
        self.save_draft();
        self.draft_sending = Some(form.clone());
        let (character, gear, weapons) = form;
        let _ = self.client.tx.send(Cmd::Create { character: Box::new(character), gear, weapons, add: true, replace });
    }

    /// Send the draft now, from a button: "Replace my character" of a
    /// rebuild, or "Send it as it is" for a draft with picks left open.
    pub fn upload_draft(&mut self) {
        if self.draft_sending.is_some() {
            return;
        }
        let replace = crate::ui::create::rebuilds(&self.draft).filter(|id| self.owns_made(id)).or_else(|| self.send_target().flatten());
        let form = self.upload_form();
        self.send_form(form, replace);
    }

    /// The game this device is joined to: the DM's address and campaign
    /// (the campaign is empty until the server has said which it runs).
    pub fn current_game(&self) -> Option<(String, String)> {
        let url = self.config.server_url.trim();
        (!url.is_empty()).then(|| (url.to_string(), self.config.campaign.clone()))
    }

    /// The player assigned this character to the game this device is joined
    /// to: only then does it go to the DM.
    pub fn assigned_here(&self, d: &Character) -> bool {
        assigned_to(d, &self.current_game())
    }

    /// False when the DM's app is too old to keep several characters per
    /// player: it would replace the one this device plays instead of adding.
    /// (A newer server always lists the played character in `mine`.)
    pub fn server_keeps_all(&self) -> bool {
        self.seat.as_ref().map(|s| s.character.is_none() || !s.mine.is_empty()).unwrap_or(false)
    }

    /// The player built this character themselves (so they may rebuild it).
    fn owns_made(&self, id: &str) -> bool {
        self.seat.as_ref().map(|s| s.made.iter().any(|m| m == id)).unwrap_or(false)
    }

    /// Where a finished draft goes by itself, if it does: `Some(None)` adds
    /// it as a new character (the player's others stay), `Some(Some(id))`
    /// updates the character the builder made from it this run. None: it
    /// doesn't go by itself (offline, game running, a character the DM gave,
    /// or the rebuild of an older character, which resets it and takes a tap).
    pub fn send_target(&self) -> Option<Option<String>> {
        if !self.can_create() {
            return None;
        }
        let rebuilds = crate::ui::create::rebuilds(&self.draft);
        match &self.draft_made {
            Some(id) if self.owns_made(id) => (self.screen == Screen::Create && rebuilds.as_deref().map(|r| r == id).unwrap_or(true)).then(|| Some(id.clone())),
            _ if rebuilds.is_some() => None,
            // adding to an older DM app would overwrite the character this device plays
            _ if !self.server_keeps_all() => None,
            // only a character the player assigned to this game goes to its DM
            _ if !self.assigned_here(&self.draft) => None,
            _ => Some(None),
        }
    }

    pub fn sends_by_itself(&self) -> bool {
        self.send_target().is_some()
    }

    /// Called every frame: remembers when the player last changed the draft.
    fn note_draft_change(&mut self) {
        if self.screen == Screen::Create && self.draft != self.draft_seen {
            self.draft_seen = self.draft.clone();
            self.draft_changed_at = Instant::now();
        }
    }

    /// Hand a finished draft to the DM without being asked. In the builder it
    /// waits until the player pauses, unless `now`.
    pub fn auto_send(&mut self, now: bool) {
        if self.draft_sending.is_some() || self.busy || self.draft.ability_method.is_empty() {
            return;
        }
        let Some(target) = self.send_target() else { return };
        if self.screen == Screen::Create && !now && self.draft_changed_at.elapsed() < SEND_PAUSE {
            return;
        }
        if !crate::ui::create::open_picks(&self.draft).is_empty() {
            return; // not complete yet: skills, spells or choices still to pick
        }
        let form = self.upload_form();
        if self.draft_sent.as_ref() == Some(&form) || self.draft_refused.as_ref() == Some(&form) {
            return;
        }
        if self.draft_problem().is_some() {
            return;
        }
        self.send_form(form, target);
    }

    /// The builder's back button: send what is finished, then show the
    /// character sheet if this device has one.
    pub fn leave_builder(&mut self) {
        if is_blank(&self.draft) && self.draft_sending.is_none() {
            // nothing was chosen: no empty character is left behind
            self.discard_draft();
        }
        self.save_draft();
        self.auto_send(true);
        let done = self.draft_sending.is_none() && self.draft_sent.is_some() && self.draft_sent == Some(self.upload_form());
        if done {
            // the DM has exactly this character: it stays on this device too,
            // linked to the DM's copy, with the player's other characters
            self.park_draft();
        }
        let assigned = self.seat.as_ref().and_then(|s| s.character.clone());
        match assigned {
            Some(id) if self.online || self.character.as_ref().map(|c| c.id == id).unwrap_or(false) => {
                if self.character.as_ref().map(|c| c.id == id).unwrap_or(false) && self.sheet.is_some() {
                    self.screen = Screen::Sheet;
                } else {
                    self.open_character(&id);
                }
            }
            _ if self.seat.is_some() && self.online => self.screen = Screen::Pick,
            _ => self.screen = Screen::Connect,
        }
    }

    /// The builder's Save button. The draft is always written to the device.
    /// Connected, a finished character goes to the DM, whose sheet it then is.
    /// Away from the DM, a finished character is made here the way the DM's
    /// server would make it, with its sheet, and becomes the main page's
    /// "Previous character"; the draft stays, so it still goes to the DM by
    /// itself at the next join. Returns true when a sheet was made here.
    pub fn save_character(&mut self) -> bool {
        self.save_draft();
        if let Some(p) = self.draft_problem() {
            self.set_status(format!("Draft saved. For a character sheet: {p}."), true);
            return false;
        }
        if self.online && self.seat.is_some() {
            self.set_status("Saved", false);
            self.leave_builder();
            return false;
        }
        let key = self.draft_key.clone();
        if key.is_empty() || !self.set_local(&key) {
            return false;
        }
        let name = self.character.as_ref().map(|c| c.name.clone()).unwrap_or_default();
        self.set_status(format!("{name} is saved: open its sheet from this list"), false);
        self.persist();
        self.screen = Screen::Characters;
        true
    }

    /// The builder's Save and exit button: saved as [`Self::save_character`] does
    /// (with its sheet once it is finished, and to the DM when connected),
    /// then back to the main page, where Your characters lists it.
    pub fn save_and_exit(&mut self) {
        self.ui_state.save_exit_ask = None;
        let name = self.draft.name.trim().to_string();
        let name = if name.is_empty() { "Your character".to_string() } else { name };
        let made_sheet = self.save_character();
        if made_sheet {
            self.set_status(format!("{name} is saved: open it from Your characters"), false);
        } else if !self.status_error {
            self.set_status(format!("{name} is saved"), false);
        } else {
            self.set_status(format!("{name} is saved as a draft: finish it from Your characters"), false);
        }
        self.go_home();
    }

    /// Level that player-made characters start at in this campaign.
    pub fn start_level(&self) -> u32 {
        let from_seat = self.seat.as_ref().map(|s| s.start_level).filter(|l| *l > 0);
        from_seat.or(self.builder.as_ref().map(|b| b.start_level)).unwrap_or(1).clamp(1, 20)
    }

    /// True when the open character is one this player built and may rebuild now.
    pub fn can_rebuild(&self) -> bool {
        self.viewing_local.is_none() && self.can_create() && self.seat.as_ref().map(|s| s.made_character).unwrap_or(false)
    }

    /// Open the builder filled in with the current character's choices.
    pub fn rebuild_character(&mut self) {
        let Some(c) = self.character.clone() else { return };
        // a rebuild of this character already under way is carried on with
        let started = self.shelf.iter().find(|p| crate::ui::create::rebuilds(&p.draft).as_deref() == Some(c.id.as_str())).map(|p| p.key.clone());
        if let Some(key) = started {
            self.edit_draft(&key);
            return;
        }
        if crate::ui::create::rebuilds(&self.draft).as_deref() == Some(c.id.as_str()) {
            self.screen = Screen::Create;
            return;
        }
        if !self.park_draft() {
            return;
        }
        let c = &c;
        let mut d = Character::default();
        d.name = c.name.clone();
        d.species = c.species.clone();
        d.background = c.background.clone();
        d.classes = c.classes.iter().take(1).cloned().collect();
        d.base_abilities = c.base_abilities;
        d.ability_method = if c.ability_method.is_empty() { "standard_array".into() } else { c.ability_method.clone() };
        d.skill_proficiencies = c.skill_proficiencies.clone();
        d.advancements = c.advancements.clone();
        d.alignment = c.alignment.clone();
        d.appearance = c.appearance.clone();
        d.personality = c.personality.clone();
        d.ideals = c.ideals.clone();
        d.bonds = c.bonds.clone();
        d.flaws = c.flaws.clone();
        d.backstory = c.backstory.clone();
        d.notes = c.notes.clone();
        d.spells.known = c.spells.known.clone();
        d.spells.prepared = c.spells.prepared.clone();
        crate::ui::create::set_rebuilds(&mut d, Some(&c.id));
        self.draft = d;
        self.screen = Screen::Create;
    }

    fn drop_character(&mut self) {
        self.config.character_id.clear();
        self.persist();
        // a sheet made on this device is not the DM's to take away
        if self.viewing_local.is_none() {
            self.character = None;
            self.synced = None;
            self.sheet = None;
            self.last_edit = None;
        }
        let _ = self.client.tx.send(Cmd::Leave);
    }

    fn on_seat(&mut self, seat: Seat, fresh: bool) {
        self.online = true;
        self.draft_check = None;
        if seat.game_live {
            // once a game has been played the character has a history: a later
            // rebuild resets it, so that takes a tap again
            self.draft_made = None;
        }
        let assigned = seat.character.clone();
        let assigned_name = seat.character_name.clone();
        self.seat = Some(seat);
        // just started and still on the main page: take note of the seat, but stay there
        let was = self.screen;
        let home = self.stay_home && self.at_home();
        match assigned {
            Some(id) => {
                let changed = id != self.config.character_id;
                if changed || (self.screen == Screen::Pick && !self.browsing) || (fresh && self.at_home() && !home) {
                    if changed {
                        self.last_edit = None;
                        self.set_status(format!("You are playing {assigned_name}"), false);
                    }
                    self.open_character(&id);
                    if home {
                        self.screen = was;
                    }
                }
            }
            None => {
                let local = self.viewing_local.is_some();
                if !self.config.character_id.is_empty() || (self.character.is_some() && !local) {
                    self.drop_character();
                }
                if (fresh && self.screen != Screen::Create && !home) || (self.screen == Screen::Sheet && !local) {
                    self.screen = Screen::Pick;
                }
            }
        }
    }

    pub fn open_character(&mut self, id: &str) {
        self.browsing = false;
        let was_local = self.viewing_local.take().is_some();
        self.config.last_local.clear();
        self.config.character_id = id.to_string();
        self.persist();
        if let Some((c, s)) = self.store.load_cached(id) {
            self.character = Some(c.clone());
            self.synced = Some(c);
            self.sheet = Some(s);
        } else if was_local || self.character.as_ref().map(|c| c.id != id).unwrap_or(false) {
            // no cached copy: don't keep showing the previous character
            self.character = None;
            self.synced = None;
            self.sheet = None;
        }
        self.screen = Screen::Sheet;
        self.tab = Tab::Stats;
        let _ = self.client.tx.send(Cmd::LoadCharacter(id.to_string()));
    }

    /// Re-derive numbers locally is not possible without the library, so the
    /// sheet comes from the server; but HP/slots live on the character, so
    /// mirror those into the cached sheet for instant feedback.
    fn mirror_state_into_sheet(&mut self) {
        if let (Some(c), Some(s)) = (&self.character, self.sheet.as_mut()) {
            s.hp_current = c.hp.current.min(s.hp_max);
            s.hp_temp = c.hp.temp;
            let mut used = c.spells.slots_used.clone();
            used.resize(9, 0);
            s.spell_slots_used = used;
            s.conditions = c.conditions.clone();
            s.exhaustion = c.exhaustion;
            s.inspiration = c.inspiration;
            s.death_saves = c.death_saves.clone();
            s.currency = c.currency.clone();
            s.spells_known = c.spells.known.clone();
            s.spells_prepared = c.spells.prepared.clone();
            s.hit_dice_used = c.hp.hit_dice_used.clone();
        }
    }

    fn pump_events(&mut self) {
        while let Ok(evt) = self.client.rx.try_recv() {
            match evt {
                Evt::Busy(b) => self.busy = b,
                Evt::Connected(info) => {
                    self.online = true;
                    // a refusal may have been the network or another campaign: try again
                    self.draft_refused = None;
                    self.refused_keys.clear();
                    self.set_status(format!("Connected to '{}'", info.campaign), false);
                    self.enter_game(&info.campaign);
                    self.info = Some(info);
                    // which screen comes next is decided by the Seat that follows
                    if self.screen == Screen::Sheet && !self.config.character_id.is_empty() {
                        let _ = self.client.tx.send(Cmd::LoadCharacter(self.config.character_id.clone()));
                    }
                }
                Evt::Disconnected(e) => {
                    self.online = false;
                    self.set_status(format!("Can't reach server: {e}"), true);
                }
                Evt::Seat { seat, fresh } => self.on_seat(seat, fresh),
                Evt::ClaimFailed(e) => {
                    self.set_status(format!("Can't take that character: {e}"), true);
                    let _ = self.client.tx.send(Cmd::Refresh);
                }
                Evt::Builder(o) => {
                    self.draft_check = None;
                    self.store.save_builder(&o);
                    self.set_builder(*o);
                    self.builder_bundled = false;
                }
                Evt::Created(seat) => {
                    let sent = self.draft_sending.take();
                    if self.screen == Screen::Create {
                        // still building: stay here, later changes update this character
                        self.draft_made = seat.character.clone();
                        self.draft_sent = sent;
                        // after a restart the draft still knows it is this character, so it is never sent twice
                        crate::ui::create::set_rebuilds(&mut self.draft, seat.character.as_deref());
                        self.save_draft();
                        self.config.character_id = seat.character.clone().unwrap_or_default();
                        self.seat = Some(seat);
                        self.persist();
                        self.set_status("Saved to the DM", false);
                    } else {
                        // sent from the main page (the characters assigned to
                        // this game go one after the other): stay on it. The
                        // character stays on this device too, linked to the
                        // DM's copy, so it is never sent twice
                        let was = self.screen;
                        let home = self.at_home();
                        crate::ui::create::set_rebuilds(&mut self.draft, seat.character.as_deref());
                        self.save_draft();
                        self.park_draft();
                        self.draft_made = None;
                        if !home {
                            self.screen = Screen::Pick;
                        }
                        self.on_seat(seat, true);
                        if home {
                            self.screen = was;
                        }
                        self.set_status("Your character is with the DM", false);
                    }
                }
                Evt::CreateFailed(e) => {
                    self.draft_refused = self.draft_sending.take();
                    if !self.draft_key.is_empty() && !self.refused_keys.contains(&self.draft_key) {
                        self.refused_keys.push(self.draft_key.clone());
                    }
                    self.set_status(format!("The DM's server didn't take your character: {e}"), true);
                    let _ = self.client.tx.send(Cmd::Refresh);
                }
                Evt::Characters(list) => self.characters = list,
                Evt::Character { character, sheet } if self.viewing_local.is_some() => {
                    // a sheet made on this device is open: keep the DM's copy for later
                    self.store.cache_character(&character, &sheet);
                    self.online = true;
                }
                Evt::Character { character, sheet } => {
                    // don't clobber edits the player is still typing
                    if self.last_edit.is_none() {
                        self.character = Some(character.clone());
                        self.synced = Some(character.clone());
                        self.store.cache_character(&character, &sheet);
                    } else {
                        self.synced = Some(character.clone());
                    }
                    self.sheet = Some(sheet);
                    self.mirror_state_into_sheet();
                    self.online = true;
                }
                Evt::Encounter(e) => self.encounter = Some(e),
                Evt::Map(m) => self.map = Some(*m),
                Evt::Walked(feet) => self.map_ui.last_walk = format!("You walked {feet} ft."),
                Evt::MapRefused(why) => {
                    // "409 Conflict: you cannot get there from here" -> the reason only
                    let why = why.rsplit(": ").next().unwrap_or(&why).to_string();
                    self.map_ui.last_walk = format!("Not possible: {why}");
                }
                Evt::Table(t) => self.table = t,
                Evt::Action(Ok(r)) => {
                    self.dice_log.insert(0, r.text.clone());
                    self.dice_log.truncate(30);
                    self.ui_state.result = Some((r.total, r.hit, r.text, Instant::now()));
                    self.status.clear();
                    self.mode = Default::default();
                }
                Evt::Action(Err(e)) => {
                    // "HTTP 409: it is not your turn" -> the reason only
                    let why = e.split_once(": ").map(|x| x.1.to_string()).unwrap_or(e);
                    self.set_status(why, true);
                }
                Evt::SpellsChosen(c) => {
                    if let Some(mine) = self.character.as_mut() {
                        mine.spells.known = c.spells.known.clone();
                        mine.spells.prepared.retain(|p| c.spells.prepared.contains(p));
                    }
                    if let Some(s) = self.synced.as_mut() {
                        s.spells.known = c.spells.known.clone();
                        s.spells.prepared.retain(|p| c.spells.prepared.contains(p));
                    }
                }
                Evt::Patched(c) => {
                    self.synced = Some(c);
                    self.set_status("Saved to DM", false);
                    let _ = self.client.tx.send(Cmd::Refresh);
                }
                Evt::ScanResult(list) => {
                    if list.is_empty() {
                        self.set_status("No dnd-dm server found on this Wi-Fi", true);
                    } else {
                        self.set_status(format!("Found {} server(s)", list.len()), false);
                        if list.len() == 1 {
                            self.url_input = list[0].0.clone();
                        }
                    }
                    self.scan_results = list;
                }
                Evt::Error(e) => {
                    if e.contains("polling") {
                        self.set_status(e, false);
                    } else {
                        if e.contains("load character") || e.contains("characters:") {
                            self.online = false;
                        }
                        self.set_status(e, true);
                    }
                }
            }
        }
    }

    /// Copy what the player wrote on the sheet of a character built on this
    /// device (campaign notes, appearance, personality, ideals, bonds, flaws,
    /// backstory) into that character, and save it.
    fn keep_writing_local(&mut self, key: &str, from: &Character) {
        let copy = |d: &mut Character| {
            d.notes = from.notes.clone();
            d.appearance = from.appearance.clone();
            d.personality = from.personality.clone();
            d.ideals = from.ideals.clone();
            d.bonds = from.bonds.clone();
            d.flaws = from.flaws.clone();
            d.backstory = from.backstory.clone();
        };
        if key == self.draft_key && !key.is_empty() {
            copy(&mut self.draft);
            self.save_draft();
        } else if let Some(p) = self.shelf.iter_mut().find(|p| p.key == key) {
            copy(&mut p.draft);
            self.store.save_draft(key, &p.draft);
        }
    }

    fn flush_edits(&mut self, force: bool) {
        if let Some(key) = self.viewing_local.clone() {
            // a sheet made on this device: the DM has no such character to change, but the
            // player's own writing (campaign notes, the Persona page) goes back to the character here
            if let Some(c) = self.character.clone().filter(|c| self.synced.as_ref() != Some(c)) {
                self.keep_writing_local(&key, &c);
            }
            self.synced = self.character.clone();
            self.last_edit = None;
            return;
        }
        let (Some(c), Some(s)) = (&self.character, &self.synced) else { return };
        if c == s {
            self.last_edit = None;
            return;
        }
        if force || self.last_edit.map(|t| t.elapsed() >= EDIT_DEBOUNCE).unwrap_or(false) {
            let patch = PlayerPatch::diff(s, c);
            let id = c.id.clone();
            if let Some(sheet) = &self.sheet {
                self.store.cache_character(c, sheet);
            }
            if self.online {
                let _ = self.client.tx.send(Cmd::Patch { id, patch });
            } else {
                self.set_status("Offline: changes kept on this device", false);
            }
            self.synced = self.character.clone();
            self.last_edit = None;
        }
    }

    /// Do something through the server (attack, cast, rest...). Edits still
    /// waiting on this device go first so the two cannot cross.
    pub fn act(&mut self, cmd: Cmd) {
        if !self.online {
            self.set_status("Not connected to the DM", true);
            return;
        }
        self.flush_edits(true);
        let _ = self.client.tx.send(cmd);
    }

    /// The id of our own token in the fight, if we are in it.
    pub fn my_token(&self) -> Option<String> {
        if let Some(t) = self.map.as_ref().and_then(|m| m.tokens.iter().find(|t| t.kind == "pc" && t.id == self.config.character_id)) {
            return Some(t.id.clone());
        }
        self.encounter.as_ref().and_then(|e| e.combatants.iter().find(|c| c.is_pc && c.id == self.config.character_id)).map(|c| c.id.clone())
    }

    /// True while a fight is on and it is our character's turn.
    pub fn my_turn(&self) -> bool {
        let Some(me) = self.my_token() else { return false };
        self.encounter.as_ref().map(|e| e.active && e.combatants.iter().any(|c| c.is_current && c.id == me)).unwrap_or(false)
    }

    pub fn roll(&mut self, formula: &str, label: &str) {
        // no dice without the table: offline the sheet is read-only
        if !self.online && self.screen == Screen::Sheet {
            self.set_status("Not connected to the DM", true);
            return;
        }
        // at the table the DM's machine rolls, so everyone sees the same dice
        if self.online && self.character.is_some() && self.seat.as_ref().map(|s| s.character.is_some()).unwrap_or(false) {
            let mode = self.mode;
            self.act(Cmd::Roll { formula: formula.to_string(), label: label.to_string(), mode });
            return;
        }
        match expr::roll(formula, &Env::new(), &mut self.rng) {
            Ok(r) => {
                let detail: Vec<String> = r.rolls.iter().map(|d| d.to_string()).collect();
                let line = if label.is_empty() { format!("{formula} = {}", r.int()) } else { format!("{label}: {formula} = {}", r.int()) };
                let line = if detail.is_empty() { line } else { format!("{line}  [{}]", detail.join(", ")) };
                self.ui_state.result = Some((r.int(), None, line.clone(), Instant::now()));
                self.dice_log.insert(0, line);
                self.dice_log.truncate(30);
            }
            Err(e) => self.dice_log.insert(0, format!("{formula}: {e}")),
        }
    }
}

impl eframe::App for PlayerApp {
    /// Keeps flick scrolling alive on touch screens. When a finger lifts,
    /// egui-winit sends "button released" and "pointer gone" in the same
    /// frame; egui 0.31 forgets the pointer's speed on "pointer gone", so the
    /// scroll area sees speed zero at the moment of release and the page
    /// stops dead. Holding "pointer gone" back by one frame lets the scroll
    /// area read the speed first.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        use egui::Event;
        if std::mem::take(&mut self.pointer_gone_pending) {
            let touching_again = raw_input.events.iter().any(|e| matches!(e, Event::PointerButton { pressed: true, .. } | Event::PointerMoved(_)));
            if !touching_again {
                raw_input.events.insert(0, Event::PointerGone);
            }
        }
        let released = raw_input.events.iter().rposition(|e| matches!(e, Event::PointerButton { pressed: false, .. }));
        if let Some(released) = released {
            let before = raw_input.events.len();
            let mut i = 0;
            raw_input.events.retain(|e| {
                i += 1;
                !(i - 1 > released && matches!(e, Event::PointerGone))
            });
            if raw_input.events.len() != before {
                self.pointer_gone_pending = true;
                ctx.request_repaint();
            }
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(500));
        self.pump_events();

        // detect edits made this frame cycle
        if let (Some(c), Some(s)) = (&self.character, &self.synced) {
            if c != s && self.last_edit.is_none() {
                self.last_edit = Some(Instant::now());
            }
        }
        self.flush_edits(false);
        self.mirror_state_into_sheet();

        // polling fallback when the websocket isn't delivering, and automatic
        // reconnect when the DM's server went away and came back
        if self.screen == Screen::Create && self.draft != self.draft_saved && self.draft_saved_at.elapsed() > Duration::from_secs(2) {
            self.save_draft();
        }
        // a finished character goes to the DM without a button, and so do the
        // ones built before joining, one after the other
        self.note_draft_change();
        self.queue_next_upload();
        self.auto_send(false);
        // a picture dropped on the window (a computer) while building a character, or on its Persona page
        if matches!(self.screen, Screen::Create | Screen::Sheet) {
            let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).filter(|p| crate::portrait::is_picture(p)).collect());
            if let Some(p) = dropped.last() {
                let who = match self.screen {
                    Screen::Create => Some(crate::portrait::Owner::Draft(self.draft_key.clone())),
                    _ if self.tab == Tab::Persona => self.sheet_portrait_owner(),
                    _ => None,
                };
                if let Some(who) = who {
                    self.import_portrait(p, &who);
                }
            }
        }
        if self.screen == Screen::Connect {
            self.watch_homebrew();
            // files dropped on the window (a computer) are homebrew to import
            let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
            if !dropped.is_empty() {
                self.import_homebrew(&dropped);
            }
        }
        if !self.at_home() && !self.config.server_url.is_empty() {
            let every = if self.online { Duration::from_secs(20) } else { Duration::from_secs(8) };
            if self.last_poll.elapsed() > every && !self.busy {
                self.last_poll = Instant::now();
                if self.online {
                    let _ = self.client.tx.send(Cmd::Refresh);
                } else {
                    let _ = self.client.tx.send(self.connect_cmd());
                }
            }
        }

        // DND_PLAYER_CREATE: once past the connect screen, or straight away on a device that has never had a server
        if self.builder.is_some() && (self.screen != Screen::Connect || self.config.server_url.is_empty()) {
            if let Some(v) = self.dev_create.take() {
                self.open_builder();
                let p: Vec<&str> = v.split(',').map(|s| s.trim()).collect();
                self.draft.name = "New hero".into();
                self.draft.species = p.first().map(|s| s.to_string()).unwrap_or_default();
                self.draft.classes = vec![dnd_core::ClassLevel { class: p.get(1).map(|s| s.to_string()).unwrap_or_default(), level: p.get(3).and_then(|l| l.parse().ok()).unwrap_or(self.start_level()), ..Default::default() }];
                self.draft.background = p.get(2).map(|s| s.to_string()).unwrap_or_default();
                // a fifth part "rogue:2" adds a second class with that many of the levels
                if let Some((c2, l2)) = p.get(4).and_then(|s| s.split_once(':')).and_then(|(c, l)| l.parse::<u32>().ok().map(|l| (c.to_string(), l))) {
                    let total = self.draft.classes[0].level;
                    if l2 >= 1 && l2 < total {
                        self.draft.classes[0].level = total - l2;
                        self.draft.classes.push(dnd_core::ClassLevel { class: c2, level: l2, ..Default::default() });
                    }
                }
            }
        }
        if self.builder.is_some() {
            if let Some(v) = self.dev_browse.take() {
                ui::browse::open_at(self, &v);
            }
        }
        if self.screen == Screen::Sheet && self.sheet.is_some() && (self.online || self.config.server_url.is_empty() || self.status_error) {
            if let Some(t) = self.start_tab.take() {
                self.tab = t;
            }
        }
        self.shot.tick(ctx);
        match self.screen {
            Screen::Connect => ui::connect::show(self, ctx),
            Screen::Characters => ui::shelf::page(self, ctx),
            Screen::Pick => ui::pick::show(self, ctx),
            Screen::Browse => ui::browse::show(self, ctx),
            Screen::Create => ui::create::show(self, ctx),
            Screen::Sheet => ui::sheet::show(self, ctx),
        }
        // the Export pop-up, over whichever screen it was opened from
        ui::shelf::export_popup(self, ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush_edits(true);
        self.save_draft();
        self.persist();
        let _ = self.client.tx.send(Cmd::Shutdown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A device that has never reached a DM builds characters from this.
    #[test]
    fn built_in_content_loads() {
        let o: BuilderOptions = serde_json::from_slice(BUNDLED_BUILDER).expect("built-in builder content parses");
        assert!(!o.species.is_empty() && !o.classes.is_empty() && !o.backgrounds.is_empty());
        assert!(!o.rules.standard_array.is_empty());
        let lib = dnd_core::builder::library_from_options(&o);
        assert_eq!(lib.classes.len(), o.classes.len());
    }

    // ---- finished characters reach the DM without a Send button

    use std::sync::{Arc, RwLock};

    fn scratch_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dnd-player-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn table() -> (Arc<RwLock<dnd_core::World>>, dnd_server::ServerHandle, String) {
        let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let world = Arc::new(RwLock::new(dnd_core::World::new(vec![content])));
        let server = dnd_server::start_local(world.clone(), 0).unwrap();
        let url = format!("http://127.0.0.1:{}", server.addr.port());
        (world, server, url)
    }

    fn finished_draft(name: &str) -> Character {
        let mut c = Character::new("", name);
        c.species = "dwarf".into();
        c.background = "acolyte".into();
        c.classes = vec![dnd_core::ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
        c.base_abilities = dnd_core::Abilities { str: 15, dex: 12, con: 14, int: 8, wis: 13, cha: 10 };
        c.ability_method = "standard_array".into();
        c.skill_proficiencies = vec!["perception".into(), "survival".into()];
        c
    }

    /// What `update` does for the draft each frame, minus the drawing.
    fn frame(app: &mut PlayerApp) {
        app.pump_events();
        app.note_draft_change();
        app.queue_next_upload();
        app.auto_send(false);
    }

    fn idle(app: &mut PlayerApp) {
        for _ in 0..20 {
            frame(app);
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn frames(app: &mut PlayerApp, what: &str, mut done: impl FnMut(&PlayerApp) -> bool) {
        let end = Instant::now() + Duration::from_secs(15);
        while Instant::now() < end {
            frame(app);
            if done(app) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("timed out waiting for {what}");
    }

    /// The player stopped touching the builder a while ago.
    fn pause(app: &mut PlayerApp) {
        app.draft_seen = app.draft.clone();
        app.draft_changed_at = Instant::now().checked_sub(SEND_PAUSE + Duration::from_millis(100)).unwrap();
    }

    fn join(app: &mut PlayerApp, url: &str, name: &str) {
        app.url_input = url.into();
        app.name_input = name.into();
        app.connect();
    }

    #[test]
    fn a_character_on_the_device_can_be_exported() {
        let dir = scratch_dir("export");
        let mut app = PlayerApp::with_context(&egui::Context::default(), dir.clone());
        app.open_builder();
        app.draft = finished_draft("Brannoc");
        app.save_draft();
        let key = app.draft_key.clone();
        let lib = app.builder_lib.take().expect("the built-in content");
        let s = app.export_sheet(&ExportWhat::Local(key), &lib).expect("a finished character has a sheet to export");
        assert_eq!(s.name, "Brannoc");
        assert!(dnd_core::export::stat_block_html(&s, &lib).contains("Brannoc"));
        // the DM's copy of a character this device never opened: said plainly
        assert!(app.export_sheet(&ExportWhat::Dm("nobody".into()), &lib).unwrap_err().contains("Open its sheet once"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_character_on_the_device_fills_the_pdf_sheet() {
        let dir = scratch_dir("export-pdf");
        let mut app = PlayerApp::with_context(&egui::Context::default(), dir.clone());
        app.open_builder();
        app.draft = finished_draft("Brannoc");
        app.draft.bonds = "My shield was my mother's.".into();
        app.save_draft();
        let key = app.draft_key.clone();
        let lib = app.builder_lib.take().expect("the built-in content");
        // the PDF is not part of the project: without it beside the project there is nothing to fill
        match app.pdf_template() {
            Ok(template) => {
                let (ch, s) = app.export_parts(&ExportWhat::Local(key), &lib).unwrap();
                let filled = dnd_core::pdf_sheet::fill(&template, &s, Some(&ch), &lib).unwrap();
                let values = dnd_core::pdf_sheet::read_values(&filled.pdf).unwrap();
                assert_eq!(values["CharacterName"], "Brannoc");
                assert_eq!(values["Bonds"], "My shield was my mother's.", "what the sheet leaves out comes from the character");
            }
            Err(e) => assert!(e.contains(dnd_core::pdf_sheet::TEMPLATE_FILE) && e.contains("Connect to the DM once"), "{e}"),
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn main_menu_stays_open_after_joining() {
        let (_world, _server, url) = table();
        let dir = scratch_dir("home");
        let mut app = PlayerApp::with_context(&egui::Context::default(), dir.clone());
        app.open_builder();
        app.draft = finished_draft("Pip");
        crate::ui::create::set_assigned_game(&mut app.draft, Some((&url, "")));
        app.save_draft();
        app.screen = Screen::Connect;
        join(&mut app, &url, "Tony");
        frames(&mut app, "the sheet after joining", |a| a.screen == Screen::Sheet && a.sheet.is_some());

        // back to the main menu (browse, your characters, your games)
        app.go_home();
        assert_eq!(app.screen, Screen::Connect);
        // the app reconnects (the DM's server answers with a fresh seat): it stays
        let _ = app.client.tx.send(app.connect_cmd());
        idle(&mut app);
        idle(&mut app);
        assert!(app.online, "still connected");
        assert_eq!(app.screen, Screen::Connect, "the main menu stays open");
        // and the sheet is one tap away
        app.open_dm_character();
        frames(&mut app, "the sheet again", |a| a.screen == Screen::Sheet);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_a_character_assigned_to_the_game_goes_to_its_dm_and_stays_here() {
        let (world, _server, url) = table();
        let dir = scratch_dir("join");
        let mut app = PlayerApp::with_context(&egui::Context::default(), dir.clone());
        // built on the bus, before ever reaching the DM
        app.open_builder();
        app.draft = finished_draft("Yes");
        app.save_draft();
        assert!(app.draft_problem().is_none(), "the draft is finished: {:?}", app.draft_problem());
        app.screen = Screen::Connect;

        // joined, but not assigned to this game: it stays on this device only
        join(&mut app, &url, "Tony");
        frames(&mut app, "connected", |a| a.online && a.seat.is_some());
        idle(&mut app);
        idle(&mut app);
        assert!(world.read().unwrap().campaign.character("yes").is_none(), "nothing goes to the DM unasked");
        assert_eq!(app.local_rows().len(), 1, "still on the device");

        // assigned to this game: it goes to the DM, and stays on the device, linked to the DM's copy
        let key = app.local_rows()[0].key.clone();
        app.assign_game(&key, app.current_game());
        frames(&mut app, "the character on the DM's side", |_| world.read().unwrap().campaign.character("yes").is_some());
        let linked = |a: &PlayerApp| a.shelf.iter().map(|p| &p.draft).chain(std::iter::once(&a.draft)).any(|d| crate::ui::create::rebuilds(d).as_deref() == Some("yes"));
        frames(&mut app, "the draft back with the others, linked to the DM's copy", |a| a.draft_sending.is_none() && linked(a));
        let w = world.read().unwrap();
        assert_eq!(w.campaign.character("yes").unwrap().player, "Tony");
        assert!(w.campaign.log.iter().any(|l| l.text == "'Tony' made the character Yes"));
        drop(w);
        let rows = app.local_rows();
        assert_eq!(rows.len(), 1, "kept on the device, once: {:?}", rows.iter().map(|r| (&r.name, &r.dm_id)).collect::<Vec<_>>());
        assert_eq!(app.store.load_drafts().len() + usize::from(!app.draft.ability_method.is_empty()), 1, "and saved there");
        // never sent twice
        idle(&mut app);
        assert_eq!(world.read().unwrap().campaign.characters.iter().filter(|c| c.name == "Yes").count(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Save in the builder, away from any DM: the character and its sheet are
    /// on the device, also after a restart, and the draft is kept for the DM.
    #[test]
    fn save_makes_a_sheet_for_previous_character() {
        let dir = scratch_dir("save");
        let mut app = PlayerApp::with_context(&egui::Context::default(), dir.clone());
        app.open_builder();

        // not finished: the draft is kept, no sheet
        app.draft = finished_draft("");
        assert!(!app.save_character());
        assert!(app.character.is_none() && app.status_error && app.screen == Screen::Create);
        assert_eq!(app.store.load_drafts().len(), 1);

        app.draft.name = "Rook".into();
        assert!(app.save_character());
        assert_eq!(app.screen, Screen::Characters);
        assert_eq!(app.character.as_ref().map(|c| c.name.as_str()), Some("Rook"));
        let sheet = app.sheet.as_ref().expect("a sheet was made");
        assert!(sheet.hp_max > 0);
        assert_eq!(app.draft.name, "Rook", "the draft stays for the DM");

        let again = PlayerApp::with_context(&egui::Context::default(), dir.clone());
        assert_eq!(again.screen, Screen::Connect);
        assert_eq!(again.character.as_ref().map(|c| c.name.as_str()), Some("Rook"));
        assert!(again.sheet.is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Save and exit goes back to the main page, finished or not; an
    /// unfinished character is kept as a draft to finish later.
    #[test]
    fn save_and_exit_goes_to_the_main_page() {
        let dir = scratch_dir("save-exit");
        let mut app = PlayerApp::with_context(&egui::Context::default(), dir.clone());
        app.open_builder();
        app.draft = finished_draft("");
        app.ui_state.save_exit_ask = Some(vec!["a name".into()]);
        app.save_and_exit();
        assert_eq!(app.screen, Screen::Connect);
        assert!(app.ui_state.save_exit_ask.is_none(), "the pop-up is closed");
        assert!(app.character.is_none());
        assert_eq!(app.store.load_drafts().len(), 1, "kept to finish later");

        app.open_builder();
        app.draft.name = "Rook".into();
        app.save_and_exit();
        assert_eq!(app.screen, Screen::Connect);
        assert_eq!(app.character.as_ref().map(|c| c.name.as_str()), Some("Rook"));
        assert!(app.status.contains("Rook") && !app.status_error, "{}", app.status);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Any number of characters can be built and looked at away from the DM;
    /// at the first join every finished one goes to the DM.
    #[test]
    fn many_characters_offline_then_all_go_to_the_dm() {
        let (world, _server, url) = table();
        let dir = scratch_dir("many");
        let mut app = PlayerApp::with_context(&egui::Context::default(), dir.clone());

        for name in ["Ash", "Birch", ""] {
            app.new_character();
            assert_eq!(app.screen, Screen::Create);
            app.draft = finished_draft(name);
            app.leave_builder();
        }
        // a builder opened and left untouched leaves nothing behind
        app.new_character();
        app.leave_builder();
        let rows = app.local_rows();
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec!["Ash", "Birch", "No name yet"]);
        assert!(rows[0].problem.is_none() && rows[1].problem.is_none() && rows[2].problem.is_some());
        assert_eq!(app.store.load_drafts().len(), 3);

        // switch between their sheets with no server anywhere
        app.view_local(&rows[0].key);
        assert_eq!((app.screen, app.character.as_ref().map(|c| c.name.clone())), (Screen::Sheet, Some("Ash".to_string())));
        app.view_local(&rows[1].key);
        assert_eq!(app.character.as_ref().map(|c| c.name.clone()), Some("Birch".to_string()));
        app.view_local(&rows[2].key);
        assert!(app.status_error, "no sheet for an unfinished character");
        assert_eq!(app.character.as_ref().map(|c| c.name.clone()), Some("Birch".to_string()));
        // and carry on building any of them
        app.edit_draft(&rows[0].key);
        assert_eq!((app.screen, app.draft.name.as_str()), (Screen::Create, "Ash"));
        app.draft.backstory = "Grew up by the sea".into();
        app.leave_builder();

        // after a restart they are all still there
        drop(app);
        let mut app = PlayerApp::with_context(&egui::Context::default(), dir.clone());
        assert_eq!(app.local_rows().len(), 3);
        assert_eq!(app.character.as_ref().map(|c| c.name.clone()), Some("Birch".to_string()), "Previous character");

        // the player picks this game for all three (the unfinished one waits until it is finished)
        for r in app.local_rows() {
            app.assign_game(&r.key, Some((url.clone(), String::new())));
        }
        join(&mut app, &url, "Tony");
        let linked = |a: &PlayerApp| a.shelf.iter().map(|p| &p.draft).chain(std::iter::once(&a.draft)).filter(|d| crate::ui::create::rebuilds(d).is_some()).count();
        frames(&mut app, "both finished characters on the DM's side", |a| {
            let w = world.read().unwrap();
            w.campaign.character("ash").is_some() && w.campaign.character("birch").is_some() && a.draft_sending.is_none() && linked(a) == 2
        });
        {
            let w = world.read().unwrap();
            assert_eq!(w.campaign.characters.len(), 2);
            assert_eq!(w.campaign.character("ash").unwrap().backstory, "Grew up by the sea");
        }
        let mine: Vec<String> = app.my_characters().into_iter().map(|c| c.id).collect();
        assert!(mine.contains(&"ash".to_string()) && mine.contains(&"birch".to_string()));
        // all three stay on the device: the two the DM has, linked to its copies, and the unfinished one
        let rows = app.local_rows();
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().any(|r| r.name == "No name yet" && r.dm_id.is_none()), "the unfinished one stays on the device");
        assert_eq!(rows.iter().filter(|r| r.dm_id.is_some()).count(), 2);
        drop(world);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn builder_sends_when_finished_and_keeps_the_dm_up_to_date() {
        let (world, _server, url) = table();
        let dir = scratch_dir("builder");
        let mut app = PlayerApp::with_context(&egui::Context::default(), dir.clone());
        join(&mut app, &url, "Sam");
        frames(&mut app, "a seat", |a| a.seat.is_some() && a.can_create());

        // not finished yet: nothing goes
        app.open_builder();
        app.draft = finished_draft("");
        // the player means to play it in this game
        crate::ui::create::set_assigned_game(&mut app.draft, Some((&url, "")));
        pause(&mut app);
        idle(&mut app);
        assert!(app.draft_sending.is_none() && world.read().unwrap().campaign.characters.is_empty());

        // named, but a pick is still open: nothing goes until it is made
        app.draft.name = "Rook".into();
        crate::ui::create::set_open_picks(&mut app.draft, &["Fighting Style (1 more)".to_string()]);
        pause(&mut app);
        idle(&mut app);
        assert!(app.draft_sending.is_none() && world.read().unwrap().campaign.characters.is_empty());

        // complete: it goes after the pause; the builder stays open
        crate::ui::create::set_open_picks(&mut app.draft, &[]);
        frame(&mut app);
        assert!(app.draft_sending.is_none(), "not while the player is still typing");
        pause(&mut app);
        frames(&mut app, "Rook on the DM's side", |a| a.draft_made.as_deref() == Some("rook"));
        assert_eq!(app.screen, Screen::Create);
        assert!(world.read().unwrap().campaign.character("rook").is_some());

        // two more changes: the DM's copy follows, one log line for both
        for story in ["Raised by bats", "Raised by bats, fed by owls"] {
            app.draft.backstory = story.into();
            pause(&mut app);
            frames(&mut app, "the update", |a| a.draft_sending.is_none() && a.draft_sent.as_ref().map(|s| s.0.backstory == story).unwrap_or(false));
        }
        {
            let w = world.read().unwrap();
            assert_eq!(w.campaign.characters.len(), 1);
            assert_eq!(w.campaign.character("rook").unwrap().backstory, "Raised by bats, fed by owls");
            assert_eq!(w.campaign.log.iter().filter(|l| l.text == "'Sam' updated their character Rook").count(), 1);
        }

        // back: the draft is done and the sheet opens
        app.leave_builder();
        frames(&mut app, "the sheet", |a| a.screen == Screen::Sheet && a.sheet.is_some());
        assert!(app.draft.ability_method.is_empty());

        // a second finished character is added, not swapped for Rook: both are the player's
        app.draft = finished_draft("Other");
        crate::ui::create::set_assigned_game(&mut app.draft, Some((&url, "")));
        frames(&mut app, "Other on the DM's side", |a| a.seat.as_ref().map(|s| s.character.as_deref() == Some("other")).unwrap_or(false));
        {
            let w = world.read().unwrap();
            assert!(w.campaign.character("rook").is_some() && w.campaign.character("other").is_some());
        }
        frames(&mut app, "the sheet of Other", |a| a.screen == Screen::Sheet && a.character.as_ref().map(|c| c.id == "other").unwrap_or(false));
        let mine: Vec<String> = app.my_characters().into_iter().map(|c| c.id).collect();
        assert_eq!(mine, vec!["rook".to_string(), "other".to_string()], "the list shows every character of the player");
        assert!(app.draft.ability_method.is_empty());

        // switch back to Rook from the list
        app.show_my_characters();
        app.claim_character("rook");
        frames(&mut app, "Rook's sheet again", |a| a.screen == Screen::Sheet && a.character.as_ref().map(|c| c.id == "rook").unwrap_or(false));
        assert!(!app.browsing);

        // rebuilding Rook (which resets it) never goes by itself; the button replaces Rook, not adds
        app.rebuild_character();
        app.draft.backstory = "A new start".into();
        pause(&mut app);
        idle(&mut app);
        assert!(!app.sends_by_itself());
        assert_eq!(world.read().unwrap().campaign.character("rook").unwrap().backstory, "Raised by bats, fed by owls");
        app.upload_draft();
        frames(&mut app, "the rebuild", |a| a.draft_sending.is_none() && a.draft_made.as_deref() == Some("rook"));
        {
            let w = world.read().unwrap();
            assert_eq!(w.campaign.characters.len(), 2);
            assert_eq!(w.campaign.character("rook").unwrap().backstory, "A new start");
        }
        drop(world);
        let _ = std::fs::remove_dir_all(dir);
    }
}
