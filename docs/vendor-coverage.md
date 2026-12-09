# Warframe shop coverage

Audit date: 2026-12-09, based on the Warframe: Tau export (44.0.0 to
44.1.4.1). The unit of coverage is a shop that issues offers: a single NPC can
handle multiple shops and a single syndicate can sell through multiple NPCs.
The export mirror's GitHub branch returned 99 vendor manifests. The syndicate export contained
40 records. The official live world state reported Nightwave affiliation
`RadioLegionIntermission16Syndicate` (Amir's Shockwave). [Export
mirror](https://browse.wf/warframe-public-export-plus/) · [Nightwave](https://www.warframe.com/en/nightwave) · [Tau launch date](https://www.warframe.com/en/news/devstream199)

## How the tabs get their data

| Data | Source and use |
| --- | --- |
| Non-standing shop stock | [ExportVendors](https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportVendors.json) supplies manifest and item paths, quantity, credit and Platinum ranges, item and Focus costs, some standing costs and rank gates, limits, and rotation flags. It includes random price pools and some event goal tags. It has no shop labels, NPC fields, locations, complete event calendar or reliable current-roll indicator. |
| Standing shop stock | [ExportSyndicates](https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportSyndicates.json) supplies the faction path, name and rank localization keys, and each favour's item path, standing cost, credit cost and required rank. No favour points to an NPC. Kahl and Nightcap's records have rank titles and empty favour lists. Their offers are vendor manifests and use Stock and Fergolyte respectively. Nightwave records are progression, with a separate Cred manifest. |
| Merchant names and bundle sizes in standing shops | [WFCD drop data](https://raw.githubusercontent.com/WFCD/warframe-drop-data/gh-pages/data/syndicates.json) supplies display item names, a `place` label that can contain `Faction (Merchant), Rank`, and sometimes a quantity before the item name. It has no game paths or navigable locations. HexDesk joins the merchant and quantity by a resolved path or an unambiguous exact name. Favours it cannot place, such as each hub's Relic Pack, which shares one path across factions, get the merchant the Warframe Wiki names. [Relic Pack](https://wiki.warframe.com/w/Relic_Pack) · [Entrati](https://wiki.warframe.com/w/Entrati) It uses the WFCD shop list as a fallback if the export is unavailable. The observed WFCD file omitted Cavia and The Hex and mislabeled Chipper's Stock as standing. |
| Item names and sets | [WFCD warframe-items](https://github.com/WFCD/warframe-items), ExportResources and the game's [English dictionary](https://github.com/calamity-inc/warframe-public-export-plus/blob/master/dict.en.json) provide name and item keys. ExportRecipes links blueprints to what they build. [ExportBundles](https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportBundles.json) supplies the bundle name or the named contents and their quantities. ExportFlavour, ExportBoosterPacks, ExportKeys, ExportCreditBundles and ExportArcanes supply additional names including Honoria, arcane packs, locators, and credit packs. |
| NPC, location and shop availability | `shop_metadata.rs` holds the verified associations for export manifests. `stores.rs` supplies location and NPC labels for standing shops. Official patch notes and the Warframe Wiki supply the associations. The table below records where each shop is shown. |
| Missing prices or stock | The bundled [shop offering table](../src/backend/crates/catalogue/data/vendor_offers.json) takes Amir's Höllvandeim and Velimir's prices from their Wiki offerings and joins them by localized item name within their own manifests. It also keeps Melica's Classroom Supplies with their Wiki stock and prices, used only when the export omits her manifest. In that case unmatched Melica item paths are marked as unverified for ownership. [Amir](https://wiki.warframe.com/w/Amir) · [Velimir](https://wiki.warframe.com/w/Velimir) · [Cephalon Melica](https://wiki.warframe.com/w/Cephalon_Melica) |
| Live traders and Nightwave | [Official world state](https://api.warframe.com/cdn/worldState.php) supplies `VoidTraders` (Baro), `PrimeVaultTraders` (Varzia) and `SeasonInfo.AffiliationTag` plus its dates (Nightwave). WFCD solar nodes name Baro's relay. Varzia's `TradeHUB1` is Maroo's Bazaar on Mars. HexDesk retains each trader's last valid offers. Nightwave selects the exact affiliation's exported manifest and shows stock as unverified if it cannot match. |

The separate WFCD world-state `syndicatesData.json` has 28 affiliation-to-name
entries. ExportRegions has navigation nodes and mission rewards. Neither file
joins an NPC or syndicate to an exported shop manifest. New export manifests
can be discovered automatically by path and preserved with unknown identity
and location. [WFCD faction names](https://raw.githubusercontent.com/WFCD/warframe-worldstate-data/master/data/syndicatesData.json) · [ExportRegions](https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportRegions.json)

The catalogue build reads the export and WFCD bodies into a shared snapshot.
The world-state runtime retains validated trader visits separately. The
`get_vendor_stores` and `get_syndicate_stores` commands combine those sources
with scanned holdings and ranks. The two tabs use those results for their
sidebar, location, stock, prices and item progress.

The catalogue fetcher validates the source shape and counts before it
stages raw bodies and their ETags in the catalogue cache. ExportSyndicates
also requires nonempty favour lists for established factions including Cavia
and The Hex. The bundle validator checks component paths and quantities.
The added sources use the existing Public Export Plus HTTPS policy for
`raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/` and
the existing 32 MiB decompressed body limit. The conditional request has a
300-second timeout. The client follows at most five redirects within the
approved origin and path. A failed refresh uses the last valid raw body
first. If a previously cached export becomes unavailable, the refresh keeps
the previous catalogue. The sources are JSON data only. The Wiki
fallback is bundled with the app.

## Vendor manifest coverage

The prices below summarize currencies. Each item, amount, purchase limit and
affordability state is read from the offers themselves. A permanent shop can
have rotating stock. An event-only shop may appear in the catalogue between
runs. Unavailable describes historical shops whose operation has ended.

The table covers the vendor catalogue. Shops of one NPC in one hub are listed as one vendor under the NPC's name. Inventory shows identified shops
with named offers, plus the rotating traders’ schedules. Archived shops
and unnamed records remain in the catalogue for diagnosis.

| Vendor or shop | NPC | Location | Availability | Offers and currency | Location and identity source |
| --- | --- | --- | --- | --- | --- |
| Teshin | Teshin | Relays · Conclave enclave | Permanent | 32 exported entries · Steel Essence | [Relay](https://wiki.warframe.com/w/Relay) |
| Arbitration Honors | Arbitration representative | Relays · Arbiters of Hexis enclave | Permanent | 53 exported entries · Vitus Essence | [Arbitrations](https://wiki.warframe.com/w/Arbitrations) |
| Aspirant Zorba | Aspirant Zorba | Relays · outside the Arbiters of Hexis enclave | Permanent | 16 exported entries · Atramentum | [Update 42](https://www.warframe.com/en/patch-notes/pc/42-0-0) |
| Ergo Glast | Ergo Glast | Relays · Perrin Sequence enclave | Permanent | 5 exported entries · Corrupted Holokey | [Ergo Glast](https://wiki.warframe.com/w/Ergo_Glast) |
| Maroo | Maroo | Maroo’s Bazaar, Mars / Clan menu | Permanent | Clan advertisements · Credits and variable Clan Vault resources (5 entries) | [Clan recruitment](https://forums.warframe.com/topic/1305861-additional-clan-recruitment-tools/) |
| Palladino | Palladino | Iron Wake, Earth | Permanent | 29 exported entries · Orokin Ducats, Riven Sliver | [Iron Wake](https://wiki.warframe.com/w/Iron_Wake) |
| Flawed Mods | — | Iron Wake, Earth · container near Cressa Tal | Permanent | 103 exported entries · Credits | [Iron Wake](https://wiki.warframe.com/w/Iron_Wake) |
| Hunhow | Hunhow | Pontis Tower, Uranus | Permanent | 53 exported entries · Emerald Talent, Crimson Talent, Titanium, Bellow Voca, Alloy Plate, Circuits, Mutalist Alad V Nav Coordinate, and others | [Pontis Tower](https://wiki.warframe.com/w/Pontis_Tower) |
| Acrithis | Acrithis | Duviri and the Dormizone | Permanent | 143 exported entries · Variable resources, Enigma Gyrum, Pathos Clamp, Kullervo's Bane, Scuttler Husk | [Acrithis](https://wiki.warframe.com/w/Acrithis) |
| Drifter Melee Weapons | — | Teshin’s Cave, Duviri | Permanent | 5 exported entries · Pathos Clamp | [Duviri](https://wiki.warframe.com/w/Duviri) |
| Focus Schools | — | Operator / Drifter Focus menu | Permanent | 50 exported entries · Focus | [Focus Represent](https://wiki.warframe.com/w/Focus_Represent) |
| Fisher Hai-Luk | Fisher Hai-Luk | Cetus, Earth | Permanent | 12 exported entries · Platinum | [Cetus](https://wiki.warframe.com/w/Cetus) |
| Old Man Suumbaat | Old Man Suumbaat | Cetus, Earth | Permanent | 6 exported entries · Platinum | [Cetus](https://wiki.warframe.com/w/Cetus) |
| Master Teasonai | Master Teasonai | Cetus, Earth | Permanent | 24 exported entries · Plains Kuaka Tag, Ashen Kuaka Tag, Ghost Kuaka Tag, Common Condroc Tag, Rogue Condroc Tag, Emperor Condroc Tag, Coastal Mergoo Tag, and others | [Cetus](https://wiki.warframe.com/w/Cetus) |
| Nakak | Nakak | Cetus, Earth | Permanent | 13 exported entries · Variable resources, Cetus Wisp | [Cetus](https://wiki.warframe.com/w/Cetus) |
| Koumei’s Shrine | — | Cetus, Earth | Permanent | 16 exported entries · Fate Pearl | [Cetus](https://wiki.warframe.com/w/Cetus) |
| The Business | The Business | Fortuna, Venus | Permanent | 42 exported entries · Platinum, Sunny Pobber Tag, Delicate Pobber Tag, Subterranean Pobber Tag, White-Breasted Virmink Tag, Dusky-Headed Virmink Tag, Red-Crested Virmink Tag, and others | [Fortuna](https://wiki.warframe.com/w/Fortuna) |
| Smokefinger | Smokefinger | Fortuna, Venus | Permanent | 6 exported entries · Platinum | [Fortuna](https://wiki.warframe.com/w/Fortuna) |
| Ticker | Ticker | Fortuna, Venus | Permanent | 57 exported entries · Credits, Variable resources, including Railjack crew | [Fortuna](https://wiki.warframe.com/w/Fortuna) |
| Little Duck | Little Duck | Fortuna, Venus · back room | Permanent | 6 exported entries · Anomaly Shard | [Fortuna](https://wiki.warframe.com/w/Fortuna) |
| Nightcap | Nightcap | Fortuna, Venus · The Airlock | Permanent | 105 exported entries · Fergolyte | [Update 40](https://www.warframe.com/en/patch-notes/pc/40-0-0) |
| Father | Father | Necralisk, Deimos | Permanent | 5 exported entries · Variable resources | [Necralisk](https://wiki.warframe.com/w/Necralisk) |
| Daughter | Daughter | Necralisk, Deimos | Permanent | 16 exported entries · Platinum, Variable resources | [Necralisk](https://wiki.warframe.com/w/Necralisk) |
| Son | Son | Necralisk, Deimos | Permanent | 54 exported entries · Platinum, Sly Vulpaphyla Tag, Crescent Vulpaphyla Tag, Panzer Vulpaphyla Tag, Purple Velocipod Tag, Green Velocipod Tag, White Velocipod Tag, and others | [Necralisk](https://wiki.warframe.com/w/Necralisk) |
| Grandmother | Grandmother | Necralisk, Deimos | Permanent | 56 exported entries · GRANDMOTHER TOKEN, Variable resources, DAUGHTER TOKEN, FATHER TOKEN, MOTHER TOKEN, OTAK TOKEN, SON TOKEN | [Necralisk](https://wiki.warframe.com/w/Necralisk) |
| Otak | Otak | Necralisk, Deimos | Permanent | 31 exported entries · Platinum, Variable resources, Rania Crystal Fragment, Belric Crystal Fragment | [Necralisk](https://wiki.warframe.com/w/Necralisk) |
| Loid | Loid | Necralisk, Deimos · Necraloid room | Permanent | 2 exported entries · Platinum | [Loid](https://wiki.warframe.com/w/Loid) |
| Loid | Loid | Sanctum Anatomica, Deimos | Permanent | 25 exported entries · Vosfor, Credits, Variable resources, Vessel Capillaries | [Loid](https://wiki.warframe.com/w/Loid_%28Original%29) |
| Bird 3 | Bird 3 | Sanctum Anatomica, Deimos | Permanent | 17 exported entries · Variable resources, Standing | [Bird 3](https://wiki.warframe.com/w/Bird_3) |
| Chipper | Chipper | Drifter’s Camp, Earth | Permanent | Styanax, weapons and supplies · Stock (19 entries) | [Chipper](https://wiki.warframe.com/w/Chipper) |
| Ordis | Ordis | Drifter’s Camp, Earth | Permanent | 12 exported entries · Vestigial Motes | [Drifter’s Camp](https://wiki.warframe.com/w/Drifter%27s_Camp) |
| Cavalero | Cavalero | Chrysalith, Zariman | Permanent | 45 exported entries · Platinum | [Chrysalith](https://wiki.warframe.com/w/Chrysalith) |
| Archimedean Yonta | Archimedean Yonta | Chrysalith, Zariman | Permanent | 24 exported entries · Voidplume Pinion, Lua Thrax Plasm, Variable resources | [Archimedean Yonta](https://wiki.warframe.com/w/Archimedean_Yonta) |
| Eleanor | Eleanor | Höllvania Central Mall | Permanent | 14 exported entries · Live Heartcell | [Update 38.5](https://www.warframe.com/en/patch-notes/pc/38-5-0) |
| Minerva | Minerva | Höllvania Central Mall · The Round Table | Permanent | 15 exported entries · Standing | [Update 38.5](https://www.warframe.com/en/patch-notes/pc/38-5-0) |
| Velimir | Velimir | Höllvania Central Mall · The Round Table | Permanent | Furnishings · Hex standing (29 entries) | [Update 38.5](https://www.warframe.com/en/patch-notes/pc/38-5-0) |
| Amir | Amir | Höllvania Central Mall · Höllvandeim | Permanent | Fables & Frontiers decorations and cosmetics · Hex standing (48 entries) | [Update 38.5](https://www.warframe.com/en/patch-notes/pc/38-5-0) |
| Flare | Flare | Höllvania Central Mall · The Round Table | Permanent | 22 exported entries · Beating Heartstrings | [Update 38.5](https://www.warframe.com/en/patch-notes/pc/38-5-0) |
| Kaya | Kaya | Höllvania Central Mall · outside The Round Table | Permanent | 8 exported entries · Pix Chip, Owned Peely Pak | [Update 38.5](https://www.warframe.com/en/patch-notes/pc/38-5-0) |
| Marie | Marie Leroux | La Cathédrale · portal in Sanctum Anatomica | Permanent | 35 exported entries · Lyroic Bridge, Ren Hypercore, Ascaris Prime, Variable resources | [Update 41](https://www.warframe.com/en/patch-notes/pc/41-0-0) |
| Lyon | Lyon Allard | La Cathédrale · portal in Sanctum Anatomica | Permanent | 17 exported entries · Echo Voca, Servoris, Variable resources | [Update 41](https://www.warframe.com/en/patch-notes/pc/41-0-0) |
| Roathe | Roathe | La Cathédrale · portal in Sanctum Anatomica | Permanent | 96 exported entries · Argon Crystal, Ascaris Prime, Belric Crystal Fragment, Rania Crystal Fragment, Coprun, Credits, Vainthorn, and others | [Update 41](https://www.warframe.com/en/patch-notes/pc/41-0-0) |
| Cephalon Melica | Cephalon Melica | Yuvan Peak, Earth / Chrysalith, Zariman | Permanent | 44 exported entries · Entropic Kuva | [Cephalon Melica](https://wiki.warframe.com/w/Cephalon_Melica) |
| Nightwave | — | Nightwave menu · Cred Offerings | Rotating | Cred Offerings · active season’s Cred (14 exported seasons) | [Nightwave](https://www.warframe.com/en/nightwave) |
| Dog Days | Nakak | Cetus, Earth | Event only | 67 exported entries · Nakak Pearls | [Dog Days](https://wiki.warframe.com/w/Dog_Days) |
| Star Days | Ticker | Fortuna, Venus | Event only | 54 exported entries · TRAINING DEBT-BOND, FAMILIAL DEBT-BOND, SHELTER DEBT-BOND, ADVANCES DEBT-BOND, MEDICAL DEBT-BOND | [Star Days](https://wiki.warframe.com/w/Star_Days) |
| Nights of Naberus | Daughter | Necralisk, Deimos | Event only | 69 exported entries · MOTHER TOKEN | [Nights of Naberus](https://wiki.warframe.com/w/Nights_of_Naberus) |
| Operation: Belly of the Beast | Ordis | Larunda Relay, Mercury | Event only | 63 exported entries · Volatile Motes | [Belly of the Beast](https://wiki.warframe.com/w/Operation%3A_Belly_of_the_Beast) |
| Operation: Eight Claw | Dominus Thrax | Dormizone | Event only | 38 exported entries · Dominus Aureus | [Eight Claw](https://www.warframe.com/en/news/operation-eight-claw) |
| Operation: Atramentum | Aspirant Zorba | Relays · outside the Arbiters of Hexis enclave | Event only | 36 exported entries · Nightmare Tatters | [Atramentum](https://wiki.warframe.com/w/Operation%3A_Atramentum) |
| Operation: Blood of Perita | Roathe | La Cathédrale · portal in Sanctum Anatomica | Event only | 59 exported entries · Marks of Valiance | [Blood of Perita](https://wiki.warframe.com/w/Operation%3A_Blood_of_Perita) |
| Epoch Operation: Taubound | Praghasa | Praghasa relay, Eris | Unavailable | 50 exported entries · Moonflesh | [Taubound](https://wiki.warframe.com/w/Epoch_Operation:_Taubound) |
| Operation: Gargoyle’s Cry | — | Clan Dojo · Jahu Gargoyle | Unavailable | 48 exported entries · Grotesque Splinter | [Gargoyle’s Cry](https://wiki.warframe.com/w/Operation%3A_Gargoyle%27s_Cry) |
| Operation: Scarlet Spear | Little Duck | Scarlet Spear Flotilla | Unavailable | 42 exported entries · Credits, Scarlet Credits | [Scarlet Spear](https://wiki.warframe.com/w/Operation%3A_Scarlet_Spear) |
| Operation: Orphix Venom | Father | Necralisk, Deimos | Unavailable | 59 exported entries · Phasic Cells | [Orphix Venom](https://wiki.warframe.com/w/Operation%3A_Orphix_Venom) |
| Operation: Ambulas Reborn | Ergo Glast | Relays · Perrin Sequence enclave | Unavailable | 12 exported entries · Animo Nav Beacon | [Ambulas Reborn](https://wiki.warframe.com/w/Operation%3A_Ambulas_Reborn) |
| Baro Ki’Teer | Baro Ki’Teer | Relay from live schedule | Rotating | Live and remembered stock · Ducats and Credits | [Baro Ki’Teer](https://wiki.warframe.com/w/Baro_Ki%27Teer) |
| Varzia | Varzia | Maroo’s Bazaar, Mars / Prime Resurgence in the Market | Permanent with rotating stock | Live and remembered stock · Aya and Regal Aya | [Varzia](https://wiki.warframe.com/w/Varzia) |

The two railjack supply manifests (`Hubs/RailjackResourcesCorpusVendorManifest`
and `Hubs/RailjackResourcesGrineerVendorManifest`, five records each) are
retained as unidentified catalogue records. They contain supplies priced in
Railjack resources. Their present access point and availability could not be
verified.
`Events/RadioLegionDummyManifest` contains a dummy purchasing item and
`KuvaKeys/KuvaKeysVendorManifest` contains two credit-priced key entries,
one of them a test key. Both are excluded. Older edition manifests are retained for Nightwave selection and
only the matching current edition is displayed.

## Syndicate coverage

| Syndicate | NPC or access point | Location | HexDesk | Status and pricing |
| --- | --- | --- | --- | --- |
| Steel Meridian | Faction enclave | Relays and Orbiter Syndicate console | Syndicates | Permanent · Standing |
| Arbiters of Hexis | Faction enclave | Relays and Orbiter Syndicate console | Syndicates | Permanent · Standing. Arbitration Honors and Zorba are separate Vendors shops. |
| Cephalon Suda | Faction enclave | Relays and Orbiter Syndicate console | Syndicates | Permanent · Standing |
| The Perrin Sequence | Faction enclave | Relays and Orbiter Syndicate console | Syndicates | Permanent · Standing. Ergo Glast's merchandise is a separate Vendors shop. |
| Red Veil | Faction enclave | Relays and Orbiter Syndicate console | Syndicates | Permanent · Standing |
| New Loka | Faction enclave | Relays and Orbiter Syndicate console | Syndicates | Permanent · Standing |
| Conclave | Teshin | Relays, Conclave enclave | Syndicates | Permanent · Standing. Teshin's Steel Path Honors is a separate shop. |
| Cephalon Simaris | Cephalon Simaris | Relays, Sanctuary | Syndicates | Permanent · Standing or Credits, depending on offer |
| The Quills | Quill Onkko | Cetus, Quills’ cave | Syndicates | Permanent · Standing |
| Vox Solaris | Little Duck | Fortuna, back room | Syndicates | Permanent · Standing. Exotic Goods for Anomaly Shards is on Vendors. |
| Ventkids | Roky | Fortuna, Ventkids’ hideout | Syndicates | Permanent · Standing |
| Ostron | Hok, Old Man Suumbaat, Fisher Hai-Luk, Master Teasonai | Cetus | Vendors | Permanent · Standing mixed with their other offers |
| Solaris United | Rude Zuud, Legs, The Business, Smokefinger | Fortuna | Vendors | Permanent · Standing mixed with their other offers |
| Entrati | Father, Daughter, Son, Otak | Necralisk | Vendors | Permanent · Standing alongside token and resource exchanges. Mother handles the faction ranks and bounties. Grandmother runs Oddities. |
| Necraloid | Loid | Necralisk, Necraloid room | Vendors | Permanent · Standing and the separate Necramech cosmetics |
| The Holdfasts | Hombask, Cavalero; Archimedean Yonta for the separate resource shops | Chrysalith | Vendors | Permanent · Standing for favours; Voidplumes, Lua Thrax Plasm and other resources at Yonta |
| Cavia | Bird 3 | Sanctum Anatomica | Syndicates and Vendors | Permanent · Standing favours in Syndicates; Shiny Treasures in Vendors, including resource prices and the weekly shard |
| The Hex | Quincy, Aoi, Eleanor and Amir for exported favours; Minerva, Velimir and Amir sell additional standing stock | Höllvania Central Mall | Syndicates and Vendors | Permanent · Standing for favours. The Vendors tab also has Flare, Kaya and Eleanor's alternate currency shops. Arthur handles ranks and Lettie exchanges Hex Treasures for Standing. |
| Kahl's Garrison | Chipper | Drifter’s Camp | Vendors | Permanent · Stock with a garrison rank requirement |
| Nightcap | Nightcap | Fortuna, The Airlock | Vendors | Permanent · Fergolyte, with Field Guide rank requirements |
| Operational Supply | Nakak | Cetus, Operation: Plague Star | Syndicates | Event only · Standing plus Credits |
| Nightwave | Cred Offerings menu | Nightwave menu | Vendors | Rotating · the live edition's Cred. Other affiliation records are season progression. |

Sources for the standing-shop NPCs and locations include the [Warframe Wiki
syndicate directory](https://wiki.warframe.com/w/Syndicates), [Update
38](https://www.warframe.com/en/patch-notes/pc/38-0-0) for core Hex merchants,
[Operation: Plague Star](https://wiki.warframe.com/w/Operation%3A_Plague_Star),
and the [Ventkids](https://wiki.warframe.com/w/Ventkids) and
[Necraloid](https://wiki.warframe.com/w/Necraloid) hubs.

The existing allowlist skipped manifests entirely and discarded unnamed offers.
It also conflated location with sidebar grouping, placed several shops under
Hubs, and assigned Grandmother's Oddities to Mother and Otak's miner stock to
Father. The syndicate view used text-only WFCD data, which omitted favours and
could not distinguish Stock from standing. The backend preserves unclassified manifests and unknown items with
diagnostic labels. Inventory hides those records and excludes them from
collection totals. When the
feeds cannot identify the merchant, the offer stays visible under its
syndicate. The item amounts and currencies remain tied to the source
offer.

Live rotation rolls for ordinary manifests, event windows for events without a
reliable schedule, membership-only discounts on Railjack Crew and owned
quantities for bundles or Wiki-only items cannot be inferred from these
feeds. The ordinary manifest views show possible stock. Random prices are
marked as variable. The in-game Market, real-money storefront, player
trades and dojo research have separate data paths or workflows. Each
new export release should be rechecked against this table.
