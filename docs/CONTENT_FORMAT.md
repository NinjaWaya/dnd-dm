# Content format

Everything is [TOML](https://toml.io). One entry per file is the normal
style (`homebrew/spells/fireball.toml`). Several entries can share a file using
an array named after the folder: `[[items]]`, `[[spells]]`, `[[creatures]]`…
(or `[[entries]]`).

A file is identified by the **folder** it is in:

| folder        | kind        | required keys          |
|---------------|-------------|------------------------|
| `species/`    | species     | `id`, `name`           |
| `classes/`    | class       | `id`, `name`           |
| `subclasses/` | subclass    | `id`, `name`, `class`  |
| `backgrounds/`| background  | `id`, `name`           |
| `items/`      | item        | `id`, `name`           |
| `feats/`      | feat        | `id`, `name`           |
| `spells/`     | spell       | `id`, `name`           |
| `creatures/`  | creature    | `id`, `name`           |

A file anywhere else needs `kind = "spell"` (etc.) at the top.
Files and folders starting with `.` or `_` are ignored. Everything not listed
below is optional and has a sensible default.

`id` is what other files refer to (`species = "dwarf"`). Use lower-case
letters, digits and `_`. Two packs with the same id: the later pack wins.

Every entry accepts `hidden = true`: player apps then never see it (DM-only
monsters, unrevealed magic items, secret subclasses). The DM app shows it
normally.

You rarely need to touch these files by hand: the **Content** tab edits every
field with forms and writes the TOML for you. Edits to base content are saved
as overrides in `homebrew/`; base files are never changed.

## Packs

A pack is a folder of content (`content/`, `homebrew/`). A `pack.toml` in it
names it, and a folder inside a pack with its own `pack.toml`
(`homebrew/XGE/pack.toml`) is a pack too, which a campaign can switch off on
the Campaign screen:

```toml
name = "Strixhaven: A Curriculum of Chaos"
description = "Options for a game at the magic university."
setting = "Strixhaven"   # optional: only for one world
```

`setting` marks everything in the pack as belonging to one world. The apps
list those options after the general ones, under a "Setting-specific" heading
and grouped by setting, so they don't crowd the everyday choices. Leave it
out for content that fits any game.

## Formulas

Any `value`, `condition`, `uses`, `prepared`, `damage` or `hp_formula` string
is a formula. Numbers, `+ - * / % ^`, parentheses, comparisons
(`< <= > >= == !=`), `&&`, `||`, `!`, dice (`1d8`, `d20`, `4d6kh3`, `2d20kl1`),
and functions `floor ceil round abs max min clamp if mod`:

| variable                  | meaning                                  |
|---------------------------|------------------------------------------|
| `level`                   | total character level                    |
| `class.<id>.level`        | levels in one class (`class.fighter.level`) |
| `pb` / `proficiency_bonus`| proficiency bonus                        |
| `str dex con int wis cha` | final ability scores                     |
| `str_mod` … `cha_mod`     | ability modifiers                        |
| `armored`, `shield`       | 1 if wearing armor / a shield            |
| `armor_light/medium/heavy`| 1 if wearing that armor category         |
| `ac`, `hp.max`, `save.<k>`, `skill.<k>`, `caster_level` | available to *later* targets (attacks, features, uses) |
| `xp`                      | experience points                        |
| `chose.<id>`              | 1 if the character picked the option `<id>` under any choice, 0 if not (`chose.ancestry_red`) |

Dice in a sheet value are averaged (`1d4` → 2.5); dice in rolls are rolled.

## Modifiers

```toml
[[modifiers]]
target = "skill.perception"   # see table
op = "add"                    # default add
value = "2"                   # formula; empty = 0
condition = "level >= 5"      # optional
min_level = 5                 # optional shortcut for the same thing
source = "Keen Eye"           # optional; otherwise the feature/item name
note = "vs. traps"            # shown on the sheet
```

Ops: `add`, `set`, `max` (take higher — Unarmored Defense, Gauntlets of Ogre
Power), `min`, `mul`, `grant` (proficiency), `expertise`, `advantage`,
`disadvantage`, `note`. Order of application for a target:
set → add → mul → max → min.

### Targets the engine understands

| target | effect |
|--------|--------|
| `ability.str` … `ability.cha` | ability score (applied first; conditions here may only use base scores and level) |
| `ability_max.str` … `ability_max.cha` | the highest the character's own bonuses raise that score (20 to start; Primal Champion adds 4). The DM's own modifiers and magic items go past it |
| `proficiency_bonus` | PB |
| `save.str` … `save.cha`, `save.all` | saving throw bonus |
| `skill.<key>`, `skill.all` | skill bonus (`expertise` op doubles PB) |
| `passive.perception` / `investigation` / `insight` | passive scores |
| `ac` | final armor class |
| `ac.base` | alternative AC formula candidate, e.g. `op = "max", value = "10 + dex_mod + con_mod"` |
| `hp.max`, `hp.per_level` | hit points |
| `initiative`, `speed`, `speed.fly`, `speed.swim`, `darkvision` | |
| `attack.melee`, `attack.ranged`, `attack.all` | weapon attack rolls |
| `damage.melee`, `damage.ranged`, `damage.all` | weapon damage (dice allowed; shown as a note) |
| `spell.attack`, `spell.dc` | |
| `attack.reach` | melee reach in feet (base 5, or 10 with the reach property): `add 5` for long arms |
| `attack.range` | weapon range in percent (base 100): `mul 2` or `set 200` doubles normal and long range |
| `spell.range` | spell range in percent (base 100), for ranges given in feet |
| `proficiency.save.<k>`, `proficiency.skill.<k>`, `proficiency.armor.<x>`, `proficiency.weapon.<item id or category>`, `proficiency.tool.<x>`, `proficiency.language.<x>` | with `op = "grant"` |
| `resistance.<type>`, `immunity.<type>`, `vulnerability.<type>` | damage defenses, with `op = "grant"`: a damage type (`fire`), `all` or `spells`. A `note` says when it holds (`note = "while raging"` shows "Bludgeoning (while raging)"); a `condition` on `chose.<id>` ties it to a pick (a dragonborn resists their ancestry's type) |
| `carrying_capacity` | |
| anything else | collected under "Other" on the sheet — invent your own |

Skill keys are the `key` values from `rules.toml` (`sleight_of_hand`, …).

## Features

Species traits, class/subclass features, background features and creature
traits/actions all use the same shape:

```toml
[[features]]
name = "Second Wind"
level = 1                       # class level (or 1)
description = "…"
uses = "1"                      # formula, optional
recharge = "short_rest"         # free text
modifiers = [ { target = "ac", op = "add", value = "1", condition = "armored" } ]
attack = { to_hit = 4, reach = "reach 5 ft.", damage = "1d6 + 2", damage_type = "slashing" }  # creatures
options = "fighting_style"      # a choice: pick from the feats tagged with this word
choose = "1"                    # how many picks (formula), e.g. "if(class.warlock.level >= 5, 3, 2)"
spells = ["bless", "cure_wounds"]   # granted spells: always prepared, never counted
spell_choice = { count = 1, list = "wizard", level = 0 }   # spells the player picks, granted the same way
expertise = "if(class.rogue.level >= 6, 4, 2)"   # skills to pick for expertise (formula)
spellcasting_ability = "cha"    # its spells cast with this ability ("choice": the one picked under it)
```

**Choices.** A feature with `options` lets the character pick that many
feats carrying the tag (Fighting Style, Eldritch Invocations, Metamagic,
Pact Boon, Draconic Ancestry, the Hunter's techniques, the Land druid's
terrain, a half-elf's +1s and skills). The picks are stored on the
character as `choices = { "Fighting Style" = ["style_defense"] }`; each
picked feat's modifiers and granted spells apply, and it shows on the sheet
as "Fighting Style: Defense". Option feats also carry the tag `option`,
which keeps them out of the general feat list at ability score
improvements. The DM picks on the Characters tab; players pick in the
builder, and the server checks every pick. The built-in options live in
`content/feats/class_options.toml`.

A choice can also give a real feat: `options = "feat"` offers any feat that
isn't a class option (the variant human), and `options = "feat:lucky,skilled"`
offers only the feats named (a background's "one feat of your choice: Lucky
or Skilled"). Prerequisites are checked as for any feat. The pick shows as
"Fortune's Favor: Skilled", and the builder asks for it on the tab of what
gives it: Background, Race or Class.

`options` may name several tags, `"skill_choice,tool_choice"`. Besides the
options in the packs, the app makes a +1 for each ability (see Feats), one for each tool and language in
`rules.toml` and each simple or martial weapon among the items: tags
`tool_choice` (or `tool_artisan`, `tool_instrument`, `tool_gaming`,
`tool_other`), `language_choice` and `weapon_choice` (or `weapon_simple`,
`weapon_martial`). Picking one grants that proficiency. An option that would only give skills, tools or languages the character already has shows in red in the builder, marked "already have", and can't be picked; so does a class skill the background, race or a feat's pick already gives (the DM's Build tab marks it the same way).

**Granted spells.** Spells in a feature's (or feat's) `spells` are always
prepared and don't count against known or prepared limits. Each unlocks
once the character can cast spells of its level (domain spells at cleric
1/3/5/7/9, oath spells at paladin 3/5/9/13/17), so list them all at once.
Species traits take a `level` (character level), so racial magic can arrive
later: the tiefling gets hellish rebuke at 3rd and darkness at 5th.

**Spell picks.** A feature with `spell_choice` lets the player pick `count`
spells of that `level` (0 = cantrip) from a class's `list` (leave it out
for any list; `"cleric,wizard"` for either): the high elf's wizard cantrip,
the Land druid's bonus cantrip. It can narrow the pick further with
`school = "divination,enchantment"`, `ritual = true`, `attack = true` (spells
that need an attack roll) or `from = ["light", "sacred_flame"]` (only those). The picks are stored in `choices` under the feature's name, are
granted like `spells`, and the server checks them. Players pick in the
builder, under "Spells from your race and features", even when their class
casts no spells.

**Casting ability.** A feature or feat whose spells are cast with an ability
of their own sets `spellcasting_ability`: a key (`"cha"` for a tiefling's
Infernal Legacy, `"int"` for Magic Initiate's wizard), `"choice"` for the
ability picked under it (Fey Touched's +1, picked as `ability_int` …, or a
`casting_int` … `casting_cha` option for a feat that only asks which ability
casts: `options = "casting_int,casting_wis,casting_cha"`), `"choice:<feature
name>"` for the pick of another feature (a fairy's later spells use Fairy
Magic's), or `"as:<feat id>"` for what another feat casts with (Adept of the
Black Robes uses Initiate of High Sorcery's). Its spells, granted or picked,
and those of options picked under it, then show with their own save DC and
attack bonus on the sheet, the exports and the player's Spells tab, and are
rolled with them. Leave it out for spells cast as the character's class.

**In a fight.** `action = "action"`, `"bonus_action"`, `"reaction"`,
`"free"` or `"passive"` on a feature or feat lists it under Actions, Bonus
actions, Reactions, Free (no action needed) or Always on on the player's
Combat tab, with its uses when it runs out. `"free"` is for something used
in a fight without an action (Action Surge, Sneak Attack, Divine Smite);
`"passive"` for something always at work in a fight (Savage Attacks,
Evasion, a fighting style). Leave it out for a feature that doesn't matter
in a fight. The DM can
set it in the Content editor ("In a fight").

**Expertise.** A feature with `expertise` lets the player pick that many
skills they are proficient in for double proficiency (the rogue and bard).
The counts of every such feature add up; the picks are the character's
`expertise`. Players pick in the builder; the server and the DM's rules
check refuse a skill they aren't proficient in, or too many.

## Species

```toml
id = "dwarf"
name = "Dwarf"
size = "Medium"          # Tiny Small Medium Large Huge Gargantuan
speed = 25
speeds = { fly = 30 }    # extra movement modes
darkvision = 60
languages = ["Common", "Dwarvish"]
description = "…"
[[modifiers]] …
[[traits]] …
```

## Classes

```toml
id = "fighter"
name = "Fighter"
hit_die = 10
primary_abilities = ["str", "dex"]
saving_throws = ["str", "con"]            # only the first class grants these
armor_proficiencies = ["light", "medium", "heavy", "shields"]
weapon_proficiencies = ["simple", "martial", "longsword"]   # categories or item ids
tool_proficiencies = []
subclass_level = 3
subclass_label = "Martial Archetype"
asi_levels = [4, 8, 12, 16, 19]
starting_equipment = ["…"]                # free text
[skill_choices]
count = 2
from = ["acrobatics", "athletics"]        # empty = any
multiclass_prerequisite = "Strength 13 or Dexterity 13"   # also "Dexterity 13 and Wisdom 13"
[multiclass]                              # what multiclassing into it gives (SRD table)
armor = ["light", "medium", "shields"]
weapons = ["simple", "martial"]
tools = ["thieves' tools"]              # read like tool_proficiencies
skills = 1                                # to choose from its skill list
[spellcasting]                            # optional; may also sit on a subclass
ability = "int"
progression = "full"                      # full | half | half_up (half caster from 1st level) | third | pact
prepared = "max(1, int_mod + class.wizard.level)"
cantrips_known = [3,3,3,4,…]              # by class level
spells_known = [ … ]                      # for "known" casters
spellbook_start = 6                       # spellbook casters: spells at level 1…
spellbook_per_level = 2                   # …and how many more each level
ritual_casting = true
spell_lists = ["wizard"]                  # extra class lists to draw from
list = ["mending", "fly"]                 # spells on this class's own list (see below)
[[features]] …
```

Slots come from `rules.toml` (`spell_slots`, `pact_slots`) using the usual
multiclass caster-level maths.

**Multiclassing.** A character's first class gives everything above; a class
taken later gives only its `[multiclass]` proficiencies (a class without one,
like the wizard, gives none). Saving throws come from the first class, and
starting equipment too. The scores (with race bonuses and improvements) must
meet the `multiclass_prerequisite` of every class the character has. Hit
points: the first class's 1st level takes the whole die, every other level
the average or a roll. Each class has its own improvements, at its own
levels (`level` plus `class` on the advancement; an empty `class` is the
first one). Players pick a second class on the builder's Class tab.

Which spells a player may choose follows from these: with `spells_known` the
character knows that many; with `spellbook_start` it has a book of that size;
with neither (cleric) it prepares straight from the whole class list.

**A class's own list.** A spell is on a class's list when its `classes`
names the class. A class from another pack can instead name its spells in
`[spellcasting] list`: after each pack loads, the class is added to those
spells' `classes`, so a homebrew class brings its whole list without
copying or changing the base pack's spells. A list entry that names no
known spell shows up as a content warning.

## Subclasses

```toml
id = "champion"
name = "Champion"
class = "fighter"
[[features]] …           # `level` is the class level
```

## Backgrounds

```toml
id = "acolyte"
name = "Acolyte"
skill_proficiencies = ["insight", "religion"]
tool_proficiencies = []      # e.g. ["gaming set"]
languages = []               # fixed languages, e.g. ["Dwarvish"]
language_choices = 2
starting_equipment = ["…"]
[feature]
name = "Shelter of the Faithful"
description = "…"
[[variants]]                 # optional other versions of the background
name = "…"
description = "…"
[[suggestions]]              # suggested characteristics, shown in both apps
name = "Personality trait"
fills = "personality"        # personality | ideals | bonds | flaws | backstory | notes
pick = 2                     # how many to choose (default 1)
options = ["…", "…"]
```

Players tap a suggestion in the builder to add it to that field (tap again
to remove it) or roll for a random one; the DM gets the same ideas from
menus on the Notes & State tab.

## Items

```toml
id = "longsword"
name = "Longsword"
kind = "weapon"            # weapon armor shield gear consumable wondrous tool ammunition
cost = "15 gp"
weight = 3.0
rarity = "common"
requires_attunement = false
description = "…"
[weapon]
damage = "1d8"
damage_type = "slashing"
category = "martial"       # simple | martial
kind = "melee"             # melee | ranged
properties = ["versatile"] # finesse light heavy two_handed thrown reach ammunition loading versatile
versatile = "1d10"
range = "80/320"
bonus = 1                  # magic +N to hit and damage
[armor]
base_ac = 16
category = "heavy"         # light | medium | heavy | shield
dex_cap = 0                # omit for unlimited (light), 2 for medium, 0 for heavy
strength_requirement = 13
stealth_disadvantage = true
bonus = 0
[[modifiers]] …            # apply while equipped (and attuned if required)
```

Attack bonus = ability mod (Str; Dex for ranged; best of both for finesse)
+ PB if proficient + `bonus` + `attack.*` modifiers. Proficiency is checked
against the weapon's `category`, the item `id`, the item name, or a
`proficiency.weapon.<x>` grant.

## Feats

```toml
id = "skilled"
name = "Skilled"
prerequisite = ""          # shown to people, e.g. "5th level, Pact of the Blade"
requires = ""              # checked by the app, e.g. "class.warlock.level >= 5 && feat.pact_blade"
description = "…"
tags = []                 # "option" + a word makes it a class option (see Choices)
spells = []               # granted spells while the character has it
[[modifiers]] …

[[features]]               # what the feat asks the player to choose
name = "Skilled"
description = "Three skills or tools, in any combination."
options = "skill_choice,tool_choice"
choose = "3"
```

**Picks.** A feat's `[[features]]` take `options`/`choose`, `spell_choice`
and `expertise` as described under Features. They apply wherever the feat
comes from (an ability score improvement, a background's or race's feat),
and the builder asks for them on that tab, Spells for spell picks. Name each
one so it reads well before its pick: a feature called "Athlete" with the
pick "+1 Strength" shows as "Athlete: +1 Strength". A pick that is itself an
option feat can have features of its own: Magic Initiate offers a class, and
the class (`tags = ["option", "magic_initiate_class"]`) offers that class's
cantrips and spell. The app also makes a +1 option for each ability, tagged `ability_choice` and
`ability_str` … `ability_cha`, for half-feats: `options = "ability_str,ability_dex"`.

**Requirements.** `requires` is a formula. Besides the usual variables it
can use `feat.<id>` (any feat or class option the character has),
`spell.<id>` (known or granted), `species.<id>`, `background.<id>` and
`subclass.<id>`, each 1 if the character has it and 0 if not. The apps also
check, without any `requires`: a subclass taken before its class level,
multiclassing without the class's `multiclass_prerequisite` scores (written
like "Strength 13 or Dexterity 13"), spells above the castable level or off
the class list, too many cantrips/spells/prepared spells, skills off the class
list, ability score improvements at the wrong level, and armor the character
isn't proficient with or strong enough for.

The DM can give a character anything: rule breaks get a red outline and are
listed under **Rules check** on the Build tab. Players can only pick what
their character qualifies for — the server refuses the rest — unless the DM
ticks **Players may break the rules** on the Campaign tab, under Rules for players (everyone) or **Let this
character's player pick options they don't qualify for** on a character's
Build tab. Those picks still show in red.

## Spells

```toml
id = "fireball"
name = "Fireball"
level = 3                 # 0 = cantrip
school = "evocation"
casting_time = "1 action"
range = "150 feet"
components = "V, S, M"
duration = "Instantaneous"
concentration = false
ritual = false
classes = ["wizard", "sorcerer"]   # a subclass id ("fiend") adds it to that subclass's list
attack = false
save = "dex"
save_half = true          # a successful save halves the damage (default: none)
upcast = "1d6"            # added per slot level above the spell's own
heal = "1d8 + mod"        # healing instead of damage; `mod` = casting modifier
revive = "1"              # brings a dead target back with this many HP ("max" = all); revivify, raise dead…
damage = "8d6"
damage_type = "fire"
area = { shape = "sphere", size = 20, width = 5 }   # sphere cube cone line cylinder
description = "…"
higher_levels = "…"
```

## Explaining content to players

Every entry's `description` is what the (i) icons and hover tips show, so
write it for someone new to the game. The apps add the numbers themselves
(a class's hit die and saves, an item's damage or AC, a spell's casting
details), so the description only needs to say what the thing is and does.
Weapon `properties` are explained from the built-in glossary.

## Creatures

```toml
id = "goblin"
name = "Goblin"
size = "Small"
kind = "humanoid (goblinoid)"
alignment = "neutral evil"
ac = 15
ac_note = "leather armor, shield"
hp = 7
hp_formula = "2d6"
cr = "1/4"
xp = 50
senses = ["darkvision 60 ft."]
languages = ["Common", "Goblin"]
damage_resistances = []
damage_immunities = []
damage_vulnerabilities = []
condition_immunities = []
spells = ["fire_bolt"]
[speed]
walk = 30
fly = 60
[abilities]
str = 8
dex = 14
con = 10
int = 10
wis = 8
cha = 8
[saves]
dex = 4            # only list proficient saves; others derive from abilities
[skills]
stealth = 6
[[traits]] …
[[actions]] …      # with attack = { to_hit, reach, damage, damage_type }
[[bonus_actions]] …
[[reactions]] …
[[legendary_actions]] …
```

Proficiency bonus is derived from CR. Omitted `hp` is averaged from `hp_formula`.

## rules.toml

Skills, proficiency bonus table, XP thresholds, point-buy costs, standard
array, distance rule, feet per square, HP mode, spell slot tables, size
categories, condition and damage type lists. Any key you omit keeps the 5e
default. See `content/rules.toml`.

## Characters (`saves/<campaign>/characters/<id>.toml`)

Only *choices* are stored; every derived number is recomputed on load:

```toml
id = "bruenor"
name = "Bruenor"
player = "Bob"
species = "dwarf"
background = "acolyte"
classes = [{ class = "fighter", subclass = "champion", level = 4 }]
base_abilities = { str = 16, dex = 12, con = 14, int = 8, wis = 10, cha = 10 }
skill_proficiencies = ["perception", "survival"]
expertise = []
feats = []
advancements = [{ level = 4, ability_increases = { str = 2 } }]
inventory = [
  { item = "chain_mail", equipped = true },
  { item = "longsword", equipped = true, qty = 1 },
  { item = "ring_of_protection", equipped = true, attuned = true, hidden = true, dm_notes = "actually cursed" },  # hidden = player app can't see it
]
dm_notes = "owes the thieves' guild 200 gp"   # never sent to players
hp = { current = 40, temp = 0 }
spells = { known = [], prepared = [], slots_used = [] }
modifiers = [{ target = "ac", op = "add", value = "1", source = "Blessing of Moradin" }]
```
