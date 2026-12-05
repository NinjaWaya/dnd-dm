# Campaign settings

A **setting** is a world that one or more campaigns are played in. It holds
what every campaign in that world shares: the calendar, the setting's own
words for things, its people, places and factions, its maps and its
timeline. Each campaign keeps its own date, so two parties can be at
different points of the same history.

Settings live in `campaigns/`, one folder each. Git ignores the folder: your
worlds stay on your machine. The folder name is the setting's id.

```
campaigns/ashen-reach/
  setting.toml     name, words, calendar
  entities.toml    NPCs, places, factions
  timeline.toml    history, secrets, sessions, planned events
  maps/<id>.toml   world maps; the pictures sit beside them
```

The DM app's **Campaign** tab picks the setting a campaign is played in,
makes new ones, copies one (for an alternate history), edits its name,
words and calendar, and moves the campaign's date along. Everything else
is edited in the files for now. The app reads them again when they
change, unless you have changes of your own in the app that aren't saved
yet. It saves a setting only when you changed it in the app.

## setting.toml

```toml
format_version = 1
name = "The Ashen Reach"
description = "A land of ash and old embers."

[terms]                 # shown in place of the usual words
session = "Chapter"
arc = "Saga"
region = "March"
currency = "crowns"
faction = "House"

[calendar]
weekdays = ["Moonday", "Ashday", "Forgeday", "Tideday", "Starday", "Restday"]
epoch_weekday = "Moonday"     # the weekday of the first day of year 1
festivals_in_week = false     # festival days have no weekday
date_format = "{weekday}, {day} of {month}, {year} {era}"

[[calendar.months]]
id = "thaw"             # what dates refer to; keep it when renaming
name = "Thaw"
days = 30

[[calendar.months]]
id = "emberwake"
name = "Emberwake Night"
days = 1
festival = true         # a festival day (or days) between months

[[calendar.eras]]
id = "be"
name = "Before Embers"
abbr = "BE"
ends_year = 0
counts_backward = true  # year 0 is 1 BE, year -1 is 2 BE, ...

[[calendar.eras]]
id = "ae"
name = "After Embers"
abbr = "AE"
starts_year = 1
```

Years are counted on one line: ..., -1, 0, 1, 2, ... Eras only change how a
year is written. An era that counts forward writes `starts_year` as its
year 1; one that counts backward writes `ends_year` as its year 1 and
counts up into the past.

`date_format` fills in `{weekday}`, `{day}`, `{month}`, `{year}`, `{era}`
(the short name, or the name if it has none) and `{era_name}`. On a
festival day with no weekday, `{weekday}` and the comma after it are left
out.

A new setting starts with a plain twelve-month calendar for you to rename.

## entities.toml

```toml
[[entities]]
id = "npc-varra"
type = "npc"            # npc, location, faction, item, ... anything
name = "Captain Varra Holt"
visibility = "lore"     # "lore": every campaign's players may know of it
description = "Commands the Cinderholm watch."
dm_notes = "Owes the Pale Abbot a debt."
tags = ["cinderholm", "watch"]
statblock = "veteran"   # a creature id from the content packs

[[entities]]
id = "loc-saltcrypt"
type = "location"
name = "The Salt Crypt"
visibility = "dm"       # "dm": hidden until a campaign learns of it
```

`visibility` is `"dm"` (the default) or `"lore"`. Older files that say
`"players"` read as `"lore"`. What one party has learned is kept by its
campaign (`revealed` in `campaign.toml`), not here, because two parties in
the same world know different things.

## timeline.toml

```toml
[[events]]
id = "evt-chapter-12"
title = "Party arrives in Cinderholm"
date = { year = 1042, month = "frostfall", day = 1 }
kind = "session"        # history, secret, session, planned, ... anything
visibility = "lore"
campaign = "webb_crooked_moon"   # the campaign's save folder; leave out for world history
session = 12
entities = ["loc-cinderholm", "npc-varra"]
description = "They came in through the ash gate."
```

The app saves events in date order. On the Campaign tab, events of kind
`planned` whose date the campaign has reached are flagged, and the next few
events after the campaign's date are listed.

## maps/&lt;id&gt;.toml

```toml
name = "The Ashen Reach"
image = "maps/ashen-reach.png"  # relative to the setting folder

[scale]
pixels_per_mile = 12.0

[[layers]]
id = "secrets"
name = "Hidden places"
visibility = "dm"

[[pins]]
entity = "loc-saltcrypt"
layer = "secrets"
x = 655.0
y = 140.0
```

What a party has explored (the fog of war) belongs to the campaign, not
the map.

## In a campaign

`saves/<campaign>/campaign.toml` names its setting and holds its date:

```toml
setting = "ashen-reach"
date = { year = 1042, month = "frostfall", day = 3 }
revealed = ["loc-saltcrypt"]
```

A campaign without a setting keeps its free-text in-game date as before.
