# Changelog

All notable changes to HexDesk will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.1.4] - 2026-12-17

### Added

- `Clear catalogue` in Settings → Data empties the item database and downloads
  all of it again. Your inventory stays.

### Fixed

- After a sale, only the warframe.market listing of the item and rank you sold
  changes. Selling Primed Continuity no longer removes your listing of
  Continuity.
- Trade messages copied from warframe.market show the item in Trading, and a
  sale of a set updates the listing of the set.
- Arcanes show their rank in the trade log.
- Changing a riven between auction and direct sale puts the old listing back
  when the new one cannot be made.
- Arcanes, relics, Ayatan sculptures, unrevealed rivens and other items that need
  more than a price can be listed on warframe.market: the order form asks for the
  type, the number per trade or the stars. Undoing a sale puts them back too.
- A built prime, such as Alternox Prime, has a Market tab with the market of its
  set, and its blueprint always opens with its own market.
- The Market tab of an item shows your own listings of it, wherever you open the
  item. Selling, buying and editing a listing are at the top, not below the list
  of sellers.
- `Wiki` opens the page of a relic. It searched for the relic with its refinement,
  such as "Meso Y2 Intact", which the wiki does not have.
- Rivens show the values and stat names of the game again, since Update 45 for
  Impact, Puncture and Slash and with the spliced stats, such as Viral and
  Status Damage. Their disposition is gone, as in the game.
- Riven listings on warframe.market name Electricity and Initial Combo the way the
  site does, and give the right value for a negative `Damage to` stat.
- Kitgun, Zaw and companion rivens go by their own name.
- The riven analyzer and the riven overlay rate a roll the way the riven sheet
  means it. Harmless negatives such as Zoom no longer count as harmful, a good
  roll needs its other stats too, and spliced stats such as Viral count. Both say
  which harmless negative a roll can still use.
- The riven overlay counts a multiplier below one, such as "x0.92 Damage to
  Grineer", as a negative, and less recoil as a positive. The analyzer shows the
  minus of less recoil too.
- After a reroll, the riven overlay compares the ratings of both rolls, so a
  harmless negative beats a harmful one. It counted good stats only. Names that
  take two lines, such as Magazine Capacity, are read on the original card too.
- Saved riven rolls show their values as the game does, also those saved from the
  riven overlay, and always carry the rating the analyzer gives them now. An edit
  that cannot be saved no longer loses the roll.
- Typing in a search field no longer waits until the list is drawn, which was
  slow in Items while Warframe runs. The browser's own suggestions no longer show
  over a field.
- In a narrow window the choice in a list such as `Sort` stays on one line, and the
  details of a relic in the Planner show the whole `Value` column again.
- The tray menu opens above the taskbar, so `Quit` is in view while Warframe runs.
- HexDesk no longer freezes while it waits for warframe.market, such as when you
  open the Market tab of an item or change a listing.

### Removed

- The Item report tab of Market, which only counted how many of an item you own.
  A report on the price and volume of items comes back in its place.

## [2.1.3] - 2026-12-16

### Added

- `warframe.market` in the item window opens the page of the item or set.

### Changed

- Every table can be sorted by its columns.
- The Market tab of an item shows sellers and buyers in tabs, with the buttons to
  copy a whisper and match a price at the start of each row.

### Fixed

- Lists such as `Sort` no longer open slowly while Warframe runs.

## [2.1.2] - 2026-12-16

### Added

- `Clear images` in Settings → Data removes the stored item images. Each one is
  downloaded again when you see it.
- `Third-party licences` on the HexDesk page lists the open-source libraries in
  the app with their licences.

### Changed

- Updated Tauri and other third-party packages, and removed packages HexDesk no
  longer needs.

### Fixed

- Downloads no longer fail when a virus scanner checks your internet traffic.
- The log is no longer emptied every time HexDesk starts.
- The connection to warframe.market should no longer stay on connecting, which
  made it hard to change your status.

## [2.1.1] - 2026-12-16

### Added

- Sort Items and Mods & Arcanes by `Recently changed`: the latest change first,
  in the order of the changelog.
- Mods & Arcanes shows on each card how much it changed recently, as Items does.
- Vendors says why an offer matches your search when its name does not.
- The item window of a relic lists its rewards, with their rarity, chance per
  refinement, price and whether you have them.
- More item names open the item window: relics and rewards in Relics, relics and
  crafting parts in the item window, parts on a Foundry card, your best relics
  and the offers of Baro Ki'Teer and Prime Resurgence in Timers, favorites,
  tracked items and materials in the modular window, and the top items, the item
  report and your listings in Market.

### Changed

- Selecting an item in the changelog opens its item window, instead of searching
  for it in Inventory.
- "Changed recently" uses the `Recently changed` sort while it is on, and goes
  back to your own sort when you turn it off.
- Every page remembers its filters until you close HexDesk, also when you switch
  to another tab or screen.
- Sorting Items by platinum or ducats lists the items without a price last,
  instead of hiding them.
- The changelog lists every change of the last 7 days instead of the last 200,
  and the changes of one scan by name.

### Fixed

- A changed mod is listed once per rank in the changelog, no longer a second
  time for its total.
- `Clear filters` clears filters you set after an earlier clear, instead of
  bringing the old ones back.
- Ranking a mod up no longer shows a red "−0" on its card.
- "Changed recently" works for Rivens. The changelog counts rivens per type, so
  it shows every riven of a type that changed.
- Vendors and Market listings find words in any order and several searches
  separated by commas, like the other pages.
- An empty list in Syndicates, Labs, Vendors and Foundry gives the right reason.
- The changelog, the modular window and Settings write numbers like the rest of
  the app.
- The clock format applies to vendor visits, the time your standing was read,
  your warframe.market status and automatically updated listings.
- Market listings says that you can list any tradeable item from Inventory.

## [2.1.0] - 2026-12-16

### Added

- The back and forward buttons of a mouse, and `Alt+Left` and `Alt+Right`, go
  back and forward in the main window: through its screens and tabs, the details
  of a location, a fissure or an activity, and the items you opened. From a part
  in the item window, back returns to the item before it. Going back also closes
  a dialog.
- Cambion Drift shows Fass or Vome and when it changes, in Timers and in the
  modular window.
- The bounties of Cetus, Orb Vallis and Cambion Drift in the details of the
  location, with their levels, reward rotation and standing or Mother Tokens. The
  card of a location shows its rotation, or that the bounties differ. Select a
  bounty for its rewards per stage with their chance, and a reward for its item
  window.
- The current bounties of the Zariman, Cavia and the Hex in the details of the
  location, with their levels, mission, task, rewards and the ally who comes
  along. The card of the Zariman shows the faction of the cycle.
- Bounty rewards you miss are marked: mods and arcanes you have no copy of, and
  blueprints and parts of items you neither own nor have mastered.
- The reset time of the Cavia bounties in Timers → World. It can be pinned like
  the others.
- Select a void fissure for its details. `Notify me next time` saves a watch for
  its tier, mission and mode.
- The details of a void fissure list your five best relics for it, with how many
  you have and the platinum you can expect.
- The Sortie and the Archon Hunt open to their missions and what they can give,
  with the chance of each reward and what you miss marked.
- Deep Archimedea and Temporal Archimedea open to their missions with the
  deviation and risks of each, the risks of the elite version marked, the
  personal modifiers and the silver, gold and legendary rewards. Every condition
  comes with what it does.
- The Steel Path Incursions of today in Daily & Weekly, with the node, mission
  type and faction of each.
- The 1999 calendar of this week in Daily & Weekly, with per day the challenge,
  the upgrades and the rewards to choose from.
- The Descendia of this week in Daily & Weekly, with the mission type of each
  floor and what it can give, also on the Steel Path. Rewards you miss are
  marked.
- Duviri has its own tab in Timers with the mood of the Spiral, when the next
  moods begin, and the tiers of both tracks of The Circuit with the progress they
  take and what they can give. Warframes of this week you miss are marked.
- The Circuit shows your own track once you have made a choice: your progress to
  the next tier, the tiers you have reached and the reward you get at each. It
  comes from the inventory scan.
- Nightwave has its own tab in Timers with the season, when it ends, and the
  daily and weekly challenges with their task, standing and the time left. Your
  rank and standing in the season, the challenges you have done and how far you
  are in the others show once the inventory scan has read them. A button opens
  the Nightwave shop in Inventory → Vendors.
- Invasions have their own tab in Timers with one card per planet, as in the
  game: both factions with their share, and the nodes with their own share and
  rewards. Rewards you miss are marked. The tab also shows how far the Balor
  Fomorian and the Razorback Armada are built.
- The arbitration of this hour and the next five in Timers → Events. It can be
  pinned to the modular window. The schedule comes from browse.wf and can differ
  from the game.
- The alerts of Gift From The Lotus have their own heading in Timers → Events,
  with the warframe they are for and the parts you miss marked.
- Alerts in Timers → Events show their location, enemy levels and credits.
- Events and Darvo's deal open to show more: what an event is about, where it is
  and its rewards, and the regular price and stock of the deal.

### Changed

- Timers is split into tabs: World, Fissures, Daily & Weekly, Duviri, Nightwave,
  Invasions and Events.
- World has one card per location with its cycle, its bounties and the time
  left. Select a card to open its details. The cycle and the bounties keep
  their own pin.
- Void fissures are shown per relic tier, all modes together, with the one that
  ends first at the top. Filter them by mode and mission type. A filter that
  hides a watched fissure says so.
- Each tier shows how many relics you can open there. Omnia counts your Lith, Meso,
  Neo and Axi relics.
- Your fissure watches are listed above the fissures. Choose several tiers,
  missions and modes at once to save them as one watch. A watch for every fissure
  can no longer be added; one you already have keeps working.
- A watch for Omnia matches only Omnia fissures, not every tier but Requiem.
  Watches for Lith to Axi still match Omnia fissures.
- A new watch notifies you about fissures that start after you add it, not about
  the ones that already run.
- Daily & Weekly groups the activities under the reset they follow. Each
  heading shows the countdown and the time of the reset on your clock.
- News is a button at the end of the Timers tabs. It shows how many items are
  new since you last opened the list.
- The tabs of a screen stay on one line in a narrow window. Tabs that do not fit
  scroll with the mouse wheel or the arrow keys.
- A right-click no longer opens the browser menu with Refresh and Print. Text
  fields keep it, to cut, copy and paste, and the changelog keeps its own menu.

### Fixed

- The Sortie shows the right boss, conditions and locations. Several were
  unknown or had a code instead of a name.
- The Archon Hunt shows its missions and the name of the archon.
- Deep Archimedea takes its reset time from its own entry instead of that of
  another activity.
- Duviri shows the right mood. HexDesk counted a sixth mood that the game does not
  have.
- Weapons in The Circuit have spaces in their name, such as Dual Toxocyst.
- The Zariman and Hex bounties no longer show `0 jobs`.
- The progress of an invasion starts at an even fight, as in the game, and that
  of the Infestation at 100%.
- Invasion rewards show their amount.
- Events, Darvo's deal and the rewards of alerts and invasions show their name in
  the game, such as Fieldron instead of Energy Component.
- Alerts that give a blueprint show that reward.
- A screen reader names the HexDesk button in Settings with its version, as it
  is on the screen.

## [2.0.3] - 2026-12-13

### Added

- Credits can be shown as Höllars or Bits, the names Höllvania and Fornax use
  for the same balance. Choose the name in the Credits window in Inventory or
  in Settings → Appearance. The name and icon change throughout the app,
  including shop prices, crafting costs and the inventory change log, and a
  search finds them under any of the names.
- Inventory, Foundry, Relics and Rivens say why your inventory is empty or no
  longer changes: the memory scanner is off, or HexDesk waits for your first
  mission or relay visit. Settings → General and the welcome screen explain it
  too, and the changelog says when the scanner is off.
- Click HexDesk at the top of the navigation or at the bottom of Settings for
  its version, updates, the community links and the welcome screen.

### Changed

- Appearance has its own tab in Settings instead of a group under General.
- Settings → General starts with the memory scanner and screen reading. The
  update check and the welcome screen moved to the HexDesk page.
- The red dot for an available update is on the HexDesk logo instead of on
  Settings. Click the logo to install the update.

### Fixed

- Credits show their own icon instead of that of an old Nightwave currency.

## [2.0.2] - 2026-12-11

### Added

- Inventory has a Honoria category next to Sigils and Glyphs. Each Honoria
  is listed under its title, such as "Chosen of Margulis Honoria", and shows
  whether you own it.

### Fixed

- Items from Warframe: Tau that you own show in Inventory with their game
  names and in the right category. This covers resources such as the Fornax
  Alliance cards and the High Moon medallions, the new mods, arcanes, relics
  and glyphs, and Brysko with his blueprints, weapons, skins and emotes. The
  inventory change log also shows these names instead of internal codes,
  including in entries logged before the update.
- Void Fissures on Fornax and Perita show the mission and planet, such as
  "Survival (Fornax)", instead of a node code.

## [2.0.1] - 2026-12-08

### Changed

- Vendors are grouped by planet, as on the star chart, with each hub as a
  heading.
- The shop navigator in Vendors, Syndicates and Labs can be made wider or
  narrower by dragging its edge. Each tab remembers its width.
- Vendors are listed under the NPC's own name. An NPC with several shops in
  one hub, such as Ticker, Acrithis and Archimedean Yonta, is one vendor.

### Fixed

- Relic Packs, Lavos parts and other standing offers that were listed under
  an unassigned merchant now show under the NPC who sells them.
- Inventory shows more shops and their in-game locations, including Cavia,
  The Hex, Chipper’s Stock shop, Ordis and Cephalon Melica. Event-only shops
  are labeled, and Nightwave uses the live season.
- Inventory hides unidentified offers and shops, and retired vendor shops.
  This keeps internal game paths out of item cards and collection totals.
- Honoria, mission keys, credit packs and standing bundles show their
  localized names in Inventory.

## [2.0.0] - 2026-12-08

### Added

- The item window shows what resources, fish, gear, railjack parts and other
  items are, where to find them, where they drop, what they take to craft and
  which items they are used in.
- The item window shows the information of the set for a part of a prime set.
- Syndicate items show what they cost in standing, per bundle where one
  purchase gives more than one, such as 5 specters.
- The Syndicates tab shows your rank and standing with each syndicate, read
  by the inventory scan: the rank next to each store in the sidebar, and
  above the cards your rank, standing and the standing you can still earn
  today. Items you can buy now with your rank and standing are marked, and
  the Filters menu has Can buy now. The standing is kept when HexDesk
  restarts.
- Inventory has a Vendors tab after Labs: what vendors such as Teshin,
  Arbitration Honors, Palladino, Nightwave and Acrithis sell, the NPCs of
  Cetus, Fortuna, the Necralisk, the Chrysalith and the Drifter's Camp, and
  Baro Ki'Teer and Varzia under Rotating. Each card shows what it costs in
  every currency, whether you can afford it, and whether the item is only
  offered in some rotations. An NPC such as Hai-Luk, Father or Hombask lists
  everything it sells in one place, also what it sells for its syndicate's
  standing, with your rank and standing above the cards and the rank each
  item needs. Baro and Varzia show where and when they are next; while they
  are away their last offers stay visible, also after HexDesk restarts. The
  Filters menu has Missing only and Can afford, and search also finds items
  by the currency they cost.
- Syndicates, Labs and Vendors have a category navigator with collection
  counts for each category. The chevron opens or closes a store group
  independently of the current selection.
- Settings shows whether the OCR models are downloaded and verified. They can
  be downloaded again or removed there, and a bar shows how far a download is.
- The Syndicates, Labs and Vendors tabs have a Sort menu: store order, name,
  owned count, and on Syndicates the standing price.
- Every collection screen can move individual filters out of the Filters menu
  onto the toolbar and move them back. HexDesk remembers the choice per screen.
- Foundry can filter recipes by required Mastery Rank and save the selection
  in a filter preset.

### Changed

- Collection toolbars have Clear filters next to search, with sort, presets
  and pinned preset chips on the row below.
- Foundry's crafting statuses and their item counts are in Filters. Pin
  Crafting status to keep them visible on the toolbar.
- Foundry uses the same navigator as Inventory and lists every category with
  items in the Foundry catalogue.
- Foundry opens the shared item window on Crafting. From any screen that
  opens an item, Crafting can show its recipe tree, what you still need and
  the Foundry tracking control.
- Items, Mods & Arcanes and Syndicates use the same Rank control next to
  Filters.
- Syndicate stores and dojo research labs moved from Foundry to Inventory, as
  the Syndicates and Labs tabs. Each tab lists its stores in a sidebar with
  how much of each you have collected, and has the toolbar of the other
  Inventory tabs: search, a Filters menu with Missing only, presets, and view
  settings for card size, images and items per page. Their items use the
  Inventory cards: a mod looks as it does in Mods & Arcanes, anything else as
  in Items, with its price and favourite star, and a click opens the item
  window. Foundry now shows only equipment. Saved syndicate presets keep
  working; a preset for a research lab is listed under Labs.
- Ostron, Solaris United, the Entrati, Necraloid, The Holdfasts and Kahl's
  Garrison are no longer on the Syndicates tab: their NPCs sell on the
  Vendors tab. A saved preset for one of them moves to Vendors, for the NPC
  it was filtered on.
- Item icons come from Digital Extremes' own game data first, with the WFCD
  images as a backup, and only the icons you actually see are downloaded.
  HexDesk no longer downloads an image for every item at start; the old image
  folder, which could take over 600 MB, is removed on the first start.
  Each icon is checked against the game data before it is saved, and the
  Data panel shows the status of the list of icons as Image Manifest.
- The item window shows only the tabs an item has something for, so an item
  that is not traded or does not drop from relics has no Market or Relics tab.
- HexDesk only downloads from the sources it knows, and only over HTTPS. A
  redirect to an unknown site or away from HTTPS is refused, and each source
  has its own size limit, so a broken or hostile answer cannot fill memory
  or come from somewhere else.
- Item images are checked before they are saved: only whole PNG, JPEG and
  WebP images of a sensible size are kept, under names that cannot reach
  outside the image folder. A broken or wrong download never replaces an
  image you already have, and only HexDesk itself can read the saved images.
- The app window only runs HexDesk's own scripts and styles and only connects
  to HexDesk itself, so downloaded data can only ever be shown as text.
- Links only open over HTTPS and on the sites HexDesk links to. A link to
  anything else is not opened, and the activity console says why.
- Downloaded data is checked before it is used: an answer that is incomplete,
  not in the expected form or far smaller or larger than usual never replaces
  the last valid copy, and the log says which source was refused and why. The
  diagnostics export lists the hash, size and fetch time of the data in use.
- Relics, the planner, Prime Sets and the item window take their relic
  rewards from the item catalogue instead of a separate download, and match
  each reward to its item directly instead of by name. The Data panel shows
  the catalogue's status in place of Drop Data.
- Prime Sets lists each prime item with the relic parts of its recipe. The
  Kavasa collar set now goes by its full name, Kavasa Prime Kubrow Collar.
- Prices and warframe.market links are found by the item itself instead of
  by its name. Companion imprints and Dual Decurion parts now have a price,
  and a fish of any size takes the price of that fish.
- Bulk prices are only downloaded when they changed, and the last ones stay
  in use when the download fails. The Data panel also shows the market item
  list.
- The saved inventory keeps only what you own. Names, categories and other
  item facts always come from the current catalogue, and a saved inventory
  from an earlier version is converted on the next start.
- The highest rank for a mod or arcane order on warframe.market is found by
  the item itself instead of by its name.
- The Data panel shows for each source whether it has data and how current
  it is: cached, fresh, stale, unavailable or refreshing, with when the data
  is from, the last attempt and the next refresh. Failed refreshes and
  sources that change state appear in the activity console.
- The worldstate is fetched in the background and Timers updates as soon as
  a new one arrives. News is fetched every 30 minutes instead of every
  minute. The Data panel shows the worldstate, its names and the news
  separately, and only reports a refresh when new data arrived.
- The Foundry's Building filter and its count no longer wait until the
  recipes of every item are loaded.
- In the Riven Analyzer, the score bar of each stat combination takes the
  colour of its verdict, so a combination with a harmful negative no longer
  shows green.
- HexDesk itself keeps your warframe.market session: it logs you back in
  at start, also while the main window is hidden in the tray, and your
  sign-in token no longer passes through the app window.
- HexDesk follows warframe.market's rules for setting your status: it
  shows the status warframe.market reports and no longer sets it again
  when warframe.market drops you to offline, and logging in no longer
  makes you invisible. "Go invisible on start" and "on close" only act
  when warframe.market shows you Online or In game.
- HexDesk checks your warframe.market status on sign-in and keeps the
  connection open while you are Online or In game. It closes the connection
  when the server reports Invisible or Offline and reopens it when you
  change your status. The WFM popover shows whether the connection is open.
  "Keep status for" offers while connected, 30 minutes, 1 hour, 2 hours or
  4 hours. Warframe.market ends a timed status even when HexDesk is closed.
  HexDesk shows when the status ends. The minutes from "Go invisible after
  a while" become the nearest choice.
- The WFM chip in the header shows your warframe.market status in the
  site's colours, In game purple and Online green, or that HexDesk is
  connecting. Click it on any screen to change your status, choose how
  long it lasts or log out, as you can on Trading.
- The status controls on Trading are more compact. When Trading cannot set
  your status, it says why: still connecting, reconnecting, or the
  connection closed, with a button to log in again.
- Log out of warframe.market from the WFM chip or the new Account section
  in Settings → Market instead of on Trading.

- Trading names your warframe.market orders, and puts riven orders with the
  riven auctions, by the item itself instead of by whether its name
  contains "riven". An order for an item HexDesk does not know shows as
  "Unknown item" and cannot be edited from HexDesk, and an order
  warframe.market sends incomplete or with impossible values is left out,
  with the reason in the log.
- The Market tab of the item window gets its order book, price history,
  48-hour median and the price a new order starts at from HexDesk itself.
  Orders and history points warframe.market sends incomplete or with
  impossible values, or with a player name that is not safe to whisper, are
  left out, and the chart stays while you switch the rank of a mod.

### Fixed

- Prime Set price labels have more contrast, and the accessible names of
  price buttons include the visible platinum amount.
- Placed toolbar filters can be reordered reliably with their drag handles or
  the Left and Right Arrow keys.
- The Rank column of a mod's sellers and buyers in the item window shows
  each order's rank instead of always "—".
- Trading no longer says "Offline — reconnecting" when nothing reconnects.
  It says "Reconnecting…" only while HexDesk is restoring its connection to
  warframe.market, and the status buttons wait until the connection is
  back.

- Items with a rank cap above 30, such as Kuva and Tenet weapons, are no
  longer shown as Mastered in Inventory at rank 30. The card and its badge
  now show Mastered only once the item reaches its own cap.
- The Rivens entry of Mods & Arcanes counts veiled rivens the same way on
  the cards, in the Owned filter and in the owned total. A veiled riven
  right after a scan could show as owned on its card and still be left out
  by the filter.
- Archon Shards and Forma in the Foundry follow each scan: a shard you take
  out or a warframe you no longer have no longer keeps showing until
  HexDesk restarts, and a window that opens or reloads shows them at once
  instead of after the next scan. Clearing the inventory cache also clears
  the mastery and Helminth state of the last scan.
- Trade whispers in Market → Trading stay when the window reloads. A
  whisper you mark Sold or Ignore is also closed for the automatic listing
  update, so a later trade with the same player no longer lowers the
  listing of that earlier whisper's item.
- Editing a riven auction refuses a buyout below the starting price, or a
  price of 0, and says why, instead of sending it to warframe.market.
- Blueprints, Credits, Endo and Platinum show their icon again. An icon that
  is only a white square or empty in one source is taken from the next one,
  and items without any icon show their first letter.
- Sigils and other icons drawn in a single light or dark tone take the text
  colour of the theme, so they stay visible on the light and the dark theme.
- The main window comes back from the tray or the taskbar at the size and
  place it had. It sometimes came back at its smallest size, and the next
  start could open it small as well.
- The Riven database is refreshed every day and kept on disk, so the Rivens
  screen and the riven overlay also have it when HexDesk starts offline. A
  refresh that misses part of the sheet keeps the last complete database
  instead of replacing it, and the weapon list updates when a new database
  arrives.
- Timers and fissure alerts could show node ids and internal paths for a
  whole session when the names failed to load at start. The names are now
  kept on disk and fetched again within minutes when they are missing.
- Forma Blueprint could show up as "2X Forma Blueprint" worth 25 ducats
  after a catalogue update. It is now always Forma Blueprint, worth 0.
- Inventory → Items could hide an item you own when another item has the
  same name, such as a companion and the resource it is caught as. Every
  item you own is listed now.
- Prime set cards show the bulk prices as soon as they are loaded instead of
  after a restart. A price that is still being fetched shows as loading
  instead of as "—".
- Items that only share a name with something on warframe.market no longer
  show its price: Flawed mods, the blueprints listed for mods and augments,
  and the Twitch skin.
- Fissure watch notifications arrive while HexDesk runs in the tray, also when
  the main window is closed.
- The Items tab no longer counts the catalogue's nameless "Blueprint" entry,
  which it did not list, in its totals.

## [1.3.0] - 2026-11-30

### Added

- A size for each overlay in Settings → Overlays, from 75 % to 150 %, apart
  from the app's text size. An open preview shows the new size while you
  move the slider.
- Move an overlay by dragging its frame, in the game or in its preview. It
  snaps to a 10 px grid, stays inside the game window and comes back in the
  same place next time. The relic reward overlay moves only up or down, so
  its cards stay above the game's own cards. The status line can be dragged
  in its preview, which now stays up until you hide it.
- Reset layout in Settings → Overlays puts every overlay back in its
  built-in place and size.
- Pick your own accent colour in Settings → General → Appearance: Custom,
  after the presets, opens a colour picker and a hex field. Where the colour
  would be hard to read, HexDesk makes it lighter on the dark theme or darker
  on the light theme, and says so. High contrast keeps its own accent, and
  the colour is back at once after a restart.
- The item window shows more about weapons, warframes, archwings and
  companions: mastery rank, polarities, stats such as critical chance, fire
  rate, health and armor, base damage per type, riven disposition, a
  warframe's abilities and passive, and what crafting the item takes, with
  how many of each component you own. Click a component to open it.
- Filter presets on more pages: Prime Sets, Mods & Arcanes, Foundry →
  Syndicates, the Relic planner (with its sort) and Market → Listings. Save
  the filters you use, pin them, and manage them for every page in
  Settings → Filters. In Syndicates, Clear filters takes the place of Show
  all.
- HexDesk has a tray icon. Click it to show or hide the window, or
  right-click it to open HexDesk, check for updates or quit. In the tray,
  overlays, the trade watcher, timers and notifications keep running.
- Settings → General → Startup and closing: choose whether closing the
  window quits HexDesk, minimizes it to the tray or asks each time (the
  default, with Remember my choice), and whether minimizing puts it in the
  taskbar or the tray. The first time HexDesk goes to the tray, a
  notification says it is still running.
- Start with Windows starts HexDesk when you sign in, without admin rights
  and also after an update. Start minimized starts it in the tray without
  showing the window.
- A Trade for ducats filter in Prime Sets shows only the sets where you
  have a spare part that is worth more at Baro Ki'Teer than on
  warframe.market, by your sell-from prices. Parts you need for one
  complete set and parts without a known price do not count.

### Changed

- The item window has a large image (or the item's first letter) with what
  the item is, how many you own and whether it trades. On a wide window its
  information sits side by side. Drops and relics, also those of a prime
  set, are tables with column headers that show every row and scroll when
  the list is long, instead of a Show all button.
- Every item window has the same tabs: Market, Info, Relics and Drops. A tab
  without data says so instead of disappearing. What selling a prime set or
  part is worth now sits on the Market tab, above the order book, and a
  prime set's Info tab shows the item it builds.
- Tables keep their columns in place while you scroll or sort, have a
  header row that stands out from the rows, and a clear line between rows
  in every theme. A narrow window scrolls the table sideways instead of
  squeezing the item names. Table text is a little larger, and every screen
  with a table, the item window included, has a Table size control from
  80 % to 150 % that it remembers. In the list view it sits in the view
  settings, where the card size is in the card view.
- The navigation links to the HexDesk Discord. Report a bug takes its place
  while Settings is open. The Discord, Report a bug and Settings icons now
  match the screen icons above them.
- The app's text size no longer changes the size of the overlays.
- The overlay windows only exist while Warframe runs or while you preview an
  overlay in Settings. Without the game, HexDesk has only its own window
  open. The status line above the game is no longer on screen while it has
  nothing to say.
- The riven overlay is now exactly as large as what it shows, at every text
  size, and looks like one card like the relic overlays, without an empty
  see-through area under it.

### Removed

- The Compact density in Settings → General. It was hardly different from
  Normal. If you had chosen it, HexDesk now starts on Normal.

### Fixed

- HexDesk opens again on the monitor where it was closed, at the same
  position and size, maximized when it was, also when the monitors use
  different scaling. When that monitor is gone, it opens fully visible on
  another one.
- The main window cannot be made so small that the navigation needs a
  scrollbar, at any text size the screen has room for.
- Foundry → Building now lists every item that is being built, such as
  sentinels and Dojo weapons, and its count matches the list for the open
  category and search.
- Ready to build shows its count without being selected first.
- Saved Foundry presets and going back and forth in the app keep the
  Building status.
- The shadow under the status line above the game is no longer cut off at
  the edge of its window.
- Starting HexDesk while it is already running no longer opens a second copy
  with duplicate overlays and hotkeys. The open window comes to the front
  instead.

## [1.2.0] - 2026-11-26

### Added

- Your own rivens in Mods & Arcanes → Rivens: every riven you own gets a card
  with its name as the game shows it, its type and polarity, rank and
  rerolls. Click a card to open it in Rivens → My rivens. Veiled rivens stay
  listed per type with how many you have.
- Sorting in the Foundry: by name (A–Z or Z–A), unmastered first, missing
  first, or by category. The app remembers the order you pick.
- An overlay theme in Settings → Overlays: the in-game overlays can stay dark
  while the app is light, follow the app, or be light. They are dark by
  default.
- Accent colour presets in Settings → General → Appearance and on the
  welcome screen: amber (the default), teal, violet, rose and steel blue. The
  accent colours buttons, selection and focus in both themes; status and game
  colours stay as they are, and high contrast keeps its own accent.
- An item info window: click an item card to see what it is and does. For mods
  and arcanes it shows the stats at any rank, drain and polarity, your copies
  per rank and where the item drops, with links to the market and the wiki.
- Prime Sets shows what selling a set is worth: the set price, the owned parts
  sold one by one and their ducats, with the better way to sell marked on a
  complete set. Sort by Most platinum to see what fetches the most, filter on
  sets that miss one part, and see which of your relics drop a missing part.
  Parts are listed in the game's order, and each part marks whether its price
  or its ducats is the better deal. In Settings → Filters you set, per ducat
  value (15, 25, 45, 65 and 100), from which price a part is worth selling.
- One item window for every item, with Market, Info, and Relics or Drops
  tabs, instead of a separate info window and market window. It opens on the
  tab you used last. For a prime set or one of its parts, a strip under the
  title switches between the set and each part and keeps the tab. A set's
  Info shows what selling it is worth and its Relics which parts each relic
  gives; a part's Info says whether to sell it or trade it for ducats, and
  its Relics lists every relic that drops it, how many of each you own per
  refinement and whether the relic is vaulted.

### Changed

- Items and Mods & Arcanes use the same item card. Mods and arcanes show their
  rarity, what they fit and their polarity, and a table of your copies per
  rank with the max rank marked; weapons and frames show mastery, the required
  mastery rank and Foundry state. Click the price to open the market. The ⋮
  menu is gone; the wiki link is in the item info window.
- Mods & Arcanes has a navigator like Items, following the game's mod
  filters: Warframe, Aura, Exilus, Primary, Secondary, Melee, Stance,
  Companion, Archwing, Arch-Gun, Arch-Melee, Necramech, Parazon, K-Drive,
  Railjack, Rivens and Other for mods, and Warframe, Weapon and Operator & Amp
  for arcanes, each with how many you own. Exilus mods also appear under their
  own type, and veiled rivens are marked as such.
- Search in Mods & Arcanes understands what mods do: it also matches damage
  types, what a mod fits, polarity, rarity, augment and exilus, and the effect
  text. Searching a combined element finds the mods that build it, as in the
  game: "viral" also finds Cold and Toxin mods. A card shows why it matched
  when the name does not say. A Filters menu narrows the list by rarity,
  polarity, augment or exilus, and owned rank.
- Mods & Arcanes shows everything by default; the Owned chip limits it to what
  you own, and Incomplete to mods you own with no copy at the max rank yet.
- New HexDesk colours: graphite surfaces in the dark theme, warm stone in the
  light theme and a copper-amber accent. The title bar, header, navigation and
  input fields each have their own surface colour, and warnings are ochre so
  they stand apart from the accent.
- Axi relics have their own colour in fissures, apart from Neo.
- The Sale, Purchase and Trade labels in the trade report use the same status
  colours as the rest of the app, so they follow the light theme, high
  contrast and the colour-blind palette.
- The light theme uses warm stone tones throughout, including input fields,
  the navigation and borders.
- Disabled input fields have a dashed border and no fill, so they no longer
  look like empty fields. A button that is saving keeps its colour while the
  spinner turns.
- Selected tabs, chips, options and toggle buttons share one selected look:
  an amber edge with a light amber fill.
- The open changelog casts a shadow that fits the light and dark theme.
- The relic reward overlay is easier to read: larger text, the platinum price
  as the main number and a "Best pick" label. Set parts show how many you own
  of how many the set needs (such as 1/2 for a part needed twice), every part
  is listed, and the part the reward gives is highlighted.
- All overlays share one look: solid cards with a clear edge, so text stays
  readable over bright game scenes.
- The relic pick overlay is clearer: each relic shows how many you have and
  the score it is ranked by, in words ("38% chance of something new"). Every
  reward shows its drop chance, platinum and ducats under named columns, a
  lock for vaulted items and a "New" label for items you do not own yet. The
  window is wider and the rows have more room.
- The riven overlay is clearer: the roll score is the headline with the
  verdict, and "Good roll for" a weapon lists the stats that make a good
  roll, checked when the roll has them. When a weapon has several good stat
  combinations, the one the roll fits best leads and the others follow under
  "Or instead", since a roll only needs one. Each rolled stat is listed once
  with what it means (good, not needed, harmless or harmful), and a
  comparison says whether the new or the original roll has more good stats.
- The mouse cursor shows what you can click: a hand on buttons, chips, tabs,
  menu items, links and the clickable bars, and a not-allowed sign on
  controls that are switched off.
- Prime Sets has a navigator by category (Warframes, Primary, Secondary,
  Melee, Companions, Archwing and Other) with how many sets you have parts
  of. The toolbar has Has parts, Complete and Dupes; the built item and vault
  filters moved to a Filters menu, and vaulted sets have a badge. Prime Sets
  no longer has filter presets.
- Search in Prime Sets also finds sets by part name, "vaulted" and category,
  and the card says why it matched.

### Fixed

- Updated third-party libraries to address reported security vulnerabilities in
  the database and XML parsing dependencies.
- The inventory and the changelog update right after a mission again. A scan
  that misses part of the inventory now updates everything it did read and
  keeps the rest, instead of being ignored until a complete scan comes in.
- Foundry shows again which of your relics drop a missing part.
- A window no longer closes when a press starts inside it and ends outside,
  such as when selecting text or switching to a shorter tab.
- A newly released prime set lists all its parts with their ducats, also
  before the public game data catches up. Citrine Prime showed only its
  blueprint and counted as complete.

## [1.1.1] - 2026-11-22

### Fixed

- Updated third-party libraries and build tooling to address reported security
  vulnerabilities.

## [1.1.0] - 2026-11-22

### Added

- A guided welcome screen for new installations covers appearance, screen
  reading, the memory scanner, overlay controls and optional testing. Existing
  installations continue normally, and the guide can be opened again from
  Settings → General. It also links to the HexDesk Discord.
- An activity console in Settings → Console shows inventory scans, overlay
  reads, updates and errors as they happen. Entries can be filtered, opened
  for details and copied into a bug report.
- A diagnostics export creates one zip in Downloads with only the information
  you choose. HexDesk attempts to redact known passwords, tokens, e-mail
  addresses and player names; review the zip before sharing it.
- Optional screen-reading feedback, off by default, lets testers mark a relic
  reward, refinement or Riven as correct or incorrect using configurable
  keys. Incorrect reads remain available after a restart and can be exported
  or discarded from the header. Reports are saved locally only when you
  choose to export them; HexDesk never uploads them automatically and never
  captures the rest of your desktop.
- Diagnostic logs can be kept for one to five days. **Remove logs** clears
  existing logs, saved OCR captures and pending test data after confirmation,
  while logging continues for the current session.
- An overlay key opens or hides the overlay for the current game screen.
  Manual mode only reads a screen when that key is pressed, while a small
  click-through status line shows what the overlay is doing.
- Optional enhanced OCR downloads about 12 MB of models to read small relic
  counts and refinement tags that Windows OCR misses.
- Updates can be checked and installed from Settings → General.

### Changed

- Settings is now a full screen with clearer categories, a more useful General
  page and the app version and update status in one place. Overlay keys are
  assigned by pressing the key you want instead of choosing from a list.
- The navigation uses larger, screen-specific icons and can collapse to icons
  only. The modular window and changelog bars are easier to open and close,
  and the changelog shows clearer, dated inventory changes.
- "Changed recently" can cover the current HexDesk session, the last hour,
  24 hours, 7 days or the complete changelog. Item badges show how long ago a
  change happened.
- Relic Reward appears as soon as two complete reads agree, marks uncertain
  card names and keeps closely spaced rewards separate. It also reacts more
  reliably when the reward screen closes or changes.
- Relic Pick opens sooner and follows the relics actually shown on screen,
  including their counts and refinements. Small OCR mistakes and temporarily
  missing text are handled more reliably.
- The Riven check now runs in the background like the relic overlays, opening
  and closing with the Riven screen without blocking the main window.
- Logs and warframe.market errors now explain what failed. Repeated messages
  are grouped, and Windows user names and player names are no longer written
  to log files.

### Removed

- The old release-build debugging tools and separate session/debug files are
  replaced by the activity console and diagnostics export. Debug files left
  behind by earlier versions are cleaned up when HexDesk starts.

### Fixed

- The inventory and the changelog update right after a mission instead of
  being delayed by about two minutes.
- "Changed recently" defaults to the current HexDesk session instead of
  showing every recorded change.
- The main window is named HexDesk in Alt+Tab, the taskbar and Task Manager.
- Clicking an active filter preset again turns it off and, when enabled,
  restores the filters that were active before it.
- The Relic Pick overlay closes by itself again when you pick a relic, back
  out or start the mission. It no longer opens after the selection screen has
  already closed.
- Relic Reward and Relic Pick now count owned parts, blueprints, Foundry jobs,
  built items and newly received rewards consistently. Warframe-part
  blueprints no longer appear to be missing from a set.
- Disabling Relic Reward stops its background screen reads, and enabling or
  disabling the Relic Reward and Riven overlays takes effect immediately.
- The Riven overlay no longer has a second border around it.
- The mouse cursor and close button work on the Relic Pick overlay, and relic
  rewards remain available there after restarting HexDesk.

## [1.0.1] - 2026-11-17

### Fixed

- Bulk prices for relic values, relic recommendations and price lists were up
  to a month out of date, because the FrameForge pricing mirror stopped
  updating on 2026-10-14. HexDesk now reads prices and ducat exceptions from
  its own mirror, [HexDeskPricing](https://github.com/OostHash/HexDeskPricing),
  which refreshes from relics.run twice a day.

### Changed

- The licence notice now names HexDesk. A new `NOTICE` file records authorship:
  the frontend was written for HexDesk, the backend is derived from FrameForge
  4.5.0.

## [1.0.0] - 2026-11-17

### Added

- Introduced the approved HexDesk emblem as scalable SVG artwork, dark and
  light application icons, transparent black and white exports, Windows icon
  assets, and a 1280 × 640 GitHub social preview.
- A free, open-source Windows desktop companion for Warframe under the HexDesk
  identity: “The Origin System, Connected.”

### Changed

- Renamed the application from FrameForge to HexDesk throughout product
  metadata, window names, notifications, network user agents, diagnostics, and
  temporary filenames.
- HexDesk uses its own configuration, data, cache, and Windows Credential
  Manager namespaces. It no longer imports FrameForge data automatically, so
  both applications can coexist.
- The HexDesk updater uses its own release endpoint and signature
  verification key.
- Rebuilt the application shell and every main screen around one consistent,
  responsive design system with shared navigation, controls, cards, tables,
  dialogs, popovers, and loading, empty, and error states.
- Reorganized the application into clearer work areas: Foundry combines
  equipment and syndicates; Inventory contains items, Prime Sets, and Mods &
  Arcanes; Market contains trading and reports; Relics contains the collection
  and planner; and Rivens contains the analyzer and owned rivens.
- Added system, dark, and light themes; normal and high contrast; a
  colour-blind palette; three interface densities; and text scaling from 80% to
  200%.
- Standardized searching, sorting, filtering, pagination, card and list views,
  image visibility, and reusable filter presets across the catalogue screens.
- Redesigned Settings as a tabbed dialog with grouped controls for General,
  Overlays, Market, Filters, Data, and Debugging.
- Reworked the header around account, update, memory scanner, warframe.market,
  and data-cache status. Report a bug and Settings now live at the bottom of
  the main navigation.
- Rebuilt the inventory changelog as a collapsible, searchable, resizable dock
  with a live change feed, Inventory shortcuts, and an optional separate
  window.
- Reworked the Modular Window with reorderable tracking, favourites, timers,
  and fissures; docked resizing; a separate-window mode; and a persistent
  collapsed rail.
- Rebuilt the relic reward, relic pick, and riven comparison overlays and their
  settings previews to use the same visual and accessibility system as the main
  application.
- Added a custom Windows title bar with standard window controls and native
  Windows 11 Snap Layout support.
- Improved narrow-window layouts, keyboard navigation, focus visibility,
  screen-reader labels, reduced-motion behaviour, and Windows forced-colour
  support.

### Removed

- FrameForge donation and Discord links.

### Platform

- Implemented the new frontend platform with React Aria, Tailwind CSS, and
  TanStack and connected it to the Rust/Tauri backend through a shared command
  contract.
- Separated the frontend and backend into pnpm and Cargo workspace packages
  under `src/frontend` and `src/backend`.
- Added central `dev`, `build`, `check`, test, Tauri, and unsigned installer
  commands.
- Added ESLint, Prettier, Vitest browser tests, Playwright accessibility and
  visual suites, generated design tokens, EditorConfig, and rustfmt rules.
- Added Windows-aware CI and pinned Node.js, pnpm, and Rust toolchain versions.
- Moved the Kitchen sink and Tokens development pages into Settings →
  Debugging.
- Condensed the README and updated repository documentation for the new layout,
  commands, installation, provenance, and licensing.
- Removed obsolete slash-command automation and editor-specific configuration.
- A per-machine NSIS installer that installs HexDesk under `Program Files`,
  registers an uninstaller, blocks downgrades, and installs WebView2 when
  needed.
- GitHub issue forms for structured bug reports and feature requests.

## Imported baseline - FrameForge 4.5.0 (2026-11-15)

### Added

- Created the initial HexDesk source snapshot. The upstream Git history was
  not imported; the GPLv3 license and attribution were retained.
