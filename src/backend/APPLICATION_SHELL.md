# Backend application shell

This document is the migration inventory for [issue #157](https://github.com/OostHash/HexDesk/issues/157).
It records the current ownership boundary; it is not a description of the desired
steady-state implementation. Update a row when its responsibility moves.

## Boundary

The backend crate owns Tauri composition, command input/output adapters, frontend
event publication, desktop windows and plugins, and service supervision. Domain
rules, provider clients, parsing, durable repositories, cache policy, capture,
scanning, and overlay interpretation belong behind crate APIs.

Use application-role names in this crate. Provider names are acceptable in public
command names for compatibility, but not as the organizing structure.

The target module map is:

```text
src/
|- main.rs
|- lib.rs
|- app/          # bootstrap, state, lifecycle, events, service supervision
|- commands/     # thin adapters grouped by capability
|- runtime/      # start, stop, and supervise crate services
`- windows/      # Tauri window, tray, and overlay-window integration
```

`keep` means the responsibility belongs in the application shell. `merge` means
the responsibility belongs here but should join a role-based module. `move` means
the implementation must move behind a crate API, although a thin command or
runtime adapter may remain. `delete` means callers should use an existing crate API.

## Inventory

| Current module | Decision | Current ownership and callers | Intended destination |
| --- | --- | --- | --- |
| `main.rs` | keep | Binary entrypoint called by the desktop executable. | Remain the binary entrypoint. |
| `lib.rs` | keep | Declares backend modules and delegates application startup. | Remain a small public entrypoint; composition lives in `app`. |
| `app/bootstrap.rs` | keep | Builds paths, settings, database connection, cached initial state, and `AppState`. | Retain composition only; move cache loading and repositories behind crate APIs. |
| `app/mod.rs` | keep | Owns Tauri builder, plugins, command registration, and application run. | Remain the composition root. |
| ~~`app/runtime.rs`~~ | merge | Completed: the thin command starts the observation service. | `commands/observation.rs`; supervision in `runtime/observation/mod.rs`. |
| `app/setup.rs` | keep | Connects logging, diagnostics, single-instance handling, tray, windows, and workers. | Retain lifecycle wiring; call service handles rather than worker implementations. |
| `app/state.rs` | keep | Holds settings, the `Database` repository handle, cache statuses and one handle per capability: `Catalogues` (`runtime/catalogue.rs`), `Inventory` (`runtime/observation/mod.rs`), `Market` (`runtime/market/mod.rs`), the published worldstate, `Presence` (`runtime/game.rs`), overlay `Switches` (`runtime/overlays/mod.rs`) and the image server. Each owner loads its own stored files. | Replace the remaining snapshots inside the handles with crate services one capability at a time. |
| `windows/events.rs` | keep | Handles main-window and Modular pop-out events: geometry persistence, tray resize, and exit when the main window is destroyed. | Remains the window event handler. |
| ~~`baseline_tests.rs`~~ | merge | Completed: the snapshot suite is the backend integration test `tests/baseline.rs`, exercising the owning crates' public APIs against recorded fixtures; bundled corrections are read from the embedded resource. | Removed from the shell root; no shell-only helpers remain. |
| ~~`blob_capture.rs`~~ | move | Completed: the worker lives in `runtime/observation/worker.rs`, delegates scanning to `hexdesk-blob`, reconciliation to `hexdesk-player`, and storage to `hexdesk-persist`. | Removed; application supervision and event publication remain under `runtime/observation`. |
| ~~`cache.rs`~~ | move | Completed: the global registry became `hexdesk_data::CacheStatuses` on `AppState`, conditional GET became `hexdesk_net::Client::get_conditional`, and `now_unix` moved to `app/clock.rs`. | Callers report through `AppState.cache`; `app/bootstrap.rs` keeps only the stored-time read. |
| ~~`captures.rs`~~ | move | Completed: capture files, safe reads, and pruning live in `hexdesk-capture`; runtime capture options and area annotation live in `runtime/captures/mod.rs`, test samples in `runtime/captures/samples.rs` and overlay-window capture in `runtime/captures/window.rs`; Tauri adapters live in `commands/captures.rs`. | Removed; capture storage is behind `hexdesk_capture::CaptureStore`, with shell policy and commands grouped by role. |
| ~~`catalogue.rs`~~ | move | Completed: commands live in `commands/catalogue.rs`, `commands/items.rs`, and `commands/player.rs`; refresh and storage live in `runtime/catalogue.rs`; scan diagnostics remain with the observation implementation. | Source rules in `hexdesk-catalogue`; application adapters in `commands` and `runtime`. |
| ~~`credentials.rs`~~ | merge | Completed: credential commands over platform credential storage now live with the WFM login/logout adapters. | `commands/market.rs`, command names preserved. |
| ~~`db.rs`~~ | move | Removed: it implemented SQLite schema, queries, repositories, and inventory-change rules in the application crate. | Completed: repositories and migrations are behind `hexdesk-persist::Database`; pure change detection is in `hexdesk-player`. |
| ~~`diagnostics.rs`~~ | merge | Completed: export assembly, log collection and old-debug cleanup live in `hexdesk-diag`; event forwarding and commands live in `commands/diagnostics.rs`; startup wiring stays in `app/setup.rs`. | Removed; callers use the crate export API and the grouped command adapters. |
| `app/events.rs` | keep | Defines frontend event names shared by runtime modules. | Remains the event-name registry; domain crates return values and do not know frontend event names. |
| ~~`game_watch.rs`~~ | move | Completed: `hexdesk-platform` owns presence state and process lookup; `runtime/game.rs` supervises polling, scanner reset and window state. | Removed; application supervision lives in `runtime/game.rs`. |
| ~~`image_cache.rs`~~ | move | Completed: item-image source rules, download, the on-disk cache and the local HTTP file server live in `hexdesk-image`; the two commands live in `commands/images.rs` and the server starts in `app/setup.rs`. | Removed; only the command adapters and startup wiring remain in the shell. |
| ~~`inventory_state.rs`~~ | move | Completed: durable player-state loading, saving and migration live in `hexdesk-persist`; the serialized model remains in `hexdesk-player`. | Removed; application callers use the owning crate APIs. |
| `commands/items.rs` | keep | Composes holdings and delegates item views to `hexdesk-data`; called only as Tauri commands/helpers. | Remains a thin adapter; move any remaining composition inputs behind a query service. |
| `commands/reset.rs` | keep | Implements the factory-reset command; `force_quit` lives in `commands/system.rs`. | Remains a thin adapter; the files to remove should come from their owning crates. |
| ~~`locale.rs`~~ | merge | Completed: thin system-locale command. | `commands/system.rs`. |
| `app/logging.rs` | keep | Adapts application settings to `hexdesk-logging`. | Remains the logging integration; the subscriber and files stay in `hexdesk-logging`. |
| ~~`log_watcher.rs`~~ | move | Completed: trade-dialog and squad-name parsing live in `hexdesk-player::ee_log`, session relics and the VoidProjections squad-size state machine in `hexdesk-overlays::ee_log`, and WFM whisper parsing in `hexdesk-market::whisper`; `runtime/ee_log/adapters.rs` keeps only the application adapters (history seeding, event emission, inventory update). | Removed from the shell root; `runtime/ee_log/mod.rs` supervises the tailer. |
| ~~`market.rs`~~ | move | Completed: entry lookup in `hexdesk-market`, the command in `commands/market.rs`, and the stored snapshot plus daily refresh in `runtime/market/items.rs`. | Cache/source policy in `hexdesk-market`; `app/bootstrap.rs` loads the stored index. |
| ~~`mem_regions.rs`~~ | move | Completed: the scan-source contract and recorded source live in `hexdesk-blob`; the live bounded region walker lives in `hexdesk-platform`. | Removed; the application composes both through the scanner adapter. |
| ~~`memory_scanner.rs`~~ | move | Completed: cached reads, stitching, candidate selection, and characterization tests live in `hexdesk-blob`; process lookup, diagnostics, publication, and the platform adapter live in `runtime/observation/memory.rs`. | Removed; application supervision remains in `runtime/observation/memory.rs`. |
| ~~`monitor.rs`~~ | move | Completed: commands and cache reset live in `commands/observation.rs`; catalogue/startup composition, event payloads, and supervision live in `runtime/observation/mod.rs`; player reconciliation lives in `hexdesk-player`. | Removed; application adapters remain grouped by role. |
| ~~`net.rs`~~ | delete | Completed: owning adapters validate their own responses through `hexdesk-net`; only the shared client construction remains in `app/net.rs`. | Removed; source-specific transport adaptation lives with each runtime or service adapter. |
| ~~`ocr/mod.rs`~~ | move | Completed: model readiness lives in `hexdesk-capture`; the setting is read by `hexdesk_persist::Snapshot::ocr_models_allowed` and the Tauri command lives in `commands/settings.rs`. | Removed; callers use the owning capture and command APIs. |
| ~~`ocr/screen.rs`~~ | move | Completed: game-area capture and OCR readers live in `hexdesk-capture`, with debug-area storage injected by the application. | `hexdesk-capture` reader APIs; the application retains only capture storage policy. |
| ~~`overlay_key.rs`~~ | merge | Completed: Tauri key commands live in `commands/overlays.rs`; shared key state, overlay-key behavior, and keyboard-hook supervision live in `runtime/input.rs`. | Removed; `commands/overlays.rs` delegates to `runtime/input.rs`, which uses the hook adapter from `hexdesk-platform`. |
| ~~`overlays/mod.rs`~~ | move | Completed: the overlay runtime lives in `runtime/overlays/` and its commands in `commands/overlays.rs`, `commands/testing.rs` and `commands/windows.rs`, the EE.log supervisor in `runtime/ee_log/mod.rs`, and the pure screen/flow/signal interpretation in `hexdesk-overlays`. | Removed from the shell root; only thin command and event adapters remain under `runtime/overlays/`. |
| ~~`overlays/pick.rs`~~ | move | Completed: capture and orchestration in `runtime/overlays/pick/mod.rs`; era names, owned-relic reconciliation and the scored payload in `hexdesk-overlays::relic_pick` with the catalogue/ownership adapter in `runtime/overlays/pick/inputs.rs`. | Removed from the shell root. |
| ~~`overlays/reward.rs`~~ | move | Completed: capture, retry orchestration and publication in `runtime/overlays/reward.rs`; card reading, confirmation, the card payload, the title-watch policy and reward-candidate narrowing in `hexdesk-overlays`. | Removed from the shell root. |
| ~~`overlays/riven.rs`~~ | move | Completed: capture and publication in `runtime/overlays/riven.rs`; card reading and view interpretation in `hexdesk-overlays` using `hexdesk-rivens` and `hexdesk-capture`. | Removed from the shell root. |
| `windows/overlays.rs` | keep | Owns Tauri overlay-window creation, placement and visibility; built-in places and drop snapping are computed by `hexdesk_overlays::layout`, and its commands live in `commands/windows.rs`. | Remains the overlay-window integration. |
| `app/paths.rs` | keep | Selects development/production roots and application directories. | Remains the path configuration; expose resolved values rather than growing new global lookups. |
| `commands/player.rs` | keep | Thin reward-card query over catalogue and player state. | Remains a thin adapter; query composition belongs behind `hexdesk-player`/`hexdesk-data`. |
| ~~`pricing.rs`~~ | move | Completed: bulk-price storage and refresh live in `runtime/market/bulk.rs`, price queries in `commands/market.rs`, and cache controls in `commands/cache.rs`. | Bulk parsing and price rules remain in `hexdesk-market`; application adapters live in `commands` and `runtime`. |
| `runtime/refresh.rs` | keep | Completed: the task list, intervals, first run and backoff ladder live in `hexdesk_data::{Task, Schedule}`; the shell starts one thread per task, maps each task to its fetcher, handles forced refreshes, and reports through `AppState.cache`. | Remains the refresh supervisor. |
| ~~`relic_pick.rs`~~ | move | Completed: era names, owned-relic reconciliation and the scored payload live in `hexdesk-overlays::relic_pick`; the shell adapter in `runtime/overlays/pick/inputs.rs` only gathers catalogue, quantities, prices and ownership. | Removed from the shell root; callers use the crate API with app state passed in. |
| ~~`resolver.rs`~~ | delete | Completed: `hexdesk-catalogue::Catalogue::resolve_name` uses the shared identity index, and the market adapter handles ambiguity logging. | Removed; callers use the owning catalogue API. |
| ~~`reward_watcher.rs`~~ | move | Completed: the EE.log watcher is supervised from `runtime/ee_log/mod.rs` and feeds the pure parsers and overlay runtime. Parsing and state extraction remain in the owning modules. | Application I/O supervision in `runtime/ee_log/mod.rs`; interpretation in `hexdesk-overlays` and the owning domain crates. |
| ~~`rivens.rs`~~ | move | Completed: commands in `commands/rivens.rs`, database lifecycle in `runtime/rivens.rs`, and card reading in `runtime/overlays/riven.rs`; roll rating stays in `hexdesk-rivens` and saved rolls in `hexdesk-persist`. | Analysis/source work in `hexdesk-rivens`, repositories in `hexdesk-persist`, thin adapters in `commands/rivens.rs`. |
| `commands/settings.rs` | keep | Thin settings load/save commands plus runtime side effects. | Remains a thin adapter; side effects expressed as service configuration updates. |
| `app/single_instance.rs` | keep | Adapts the platform single-instance guard to Tauri window activation. | Remains the single-instance integration. |
| `commands/stats.rs` | keep | Thin tracking/history commands over `hexdesk-persist` repositories. | Remains a thin adapter. |
| `commands/catalogue.rs` | keep | Completed: only the catalogue rebuild command remains; the syndicate and research-lab stores are built by `hexdesk_data::{syndicate_stores, research_lab_stores}` behind `commands/stores.rs`. | Remains a thin adapter. |
| ~~`testing/mod.rs`~~ | merge | Completed: the `Testing` service lives in `runtime/testing.rs` and owns prompt state, notices, events, and window publication; sample storage and report assembly are in `hexdesk-capture`. | Removed; thin commands remain in `commands/testing.rs`. |
| ~~`testing/store.rs`~~ | move | Completed: test-sample files, pruning, and report assembly live in `hexdesk_capture::TestSamples`; the `SampleStore` adapter and zip write live in `runtime/captures/samples.rs`. | Removed implementation; the thin adapter keeps the feedback store on the capture API. |
| ~~`testing/thumbnail.rs`~~ | move | Completed: the brightness grid and same-screen check live in `hexdesk-capture`. | Removed; sample saving uses the capture thumbnail. |
| `commands/trades.rs` | keep | Thin trade-history commands over `hexdesk-persist` repositories. | Remains a thin adapter. |
| `windows/tray.rs` | keep | Owns Tauri tray, main-window visibility, quit, and autostart integration. | Remains the tray integration; platform autostart stays behind `hexdesk-platform`. |
| ~~`updater.rs`~~ | merge | Completed: thin Tauri updater commands and error translation. | `commands/system.rs`. |
| ~~`wfcd.rs`~~ | move | Completed: source selection, fallback and aggregation live in `hexdesk-catalogue`; body storage, ETags, the fetch lock and network wiring live in `runtime/catalogue.rs`. | Typed source rules in `hexdesk-catalogue::sources::fetch_sources`; application I/O in `runtime/catalogue.rs`. |
| ~~`wfm.rs`~~ | move | Completed: requests, answers and price/session parsing live in `hexdesk-market`; the client seam in `runtime/market/client/` holds the session and caches, sends through `hexdesk-net` and maps transport errors for the UI. | Removed from the shell root; callers use `runtime::market::client` as the service handle. |
| `commands/market.rs` | keep | Tauri adapters over WFM plus auction-id persistence and some session orchestration. | Remains the market adapter; persistence belongs behind `hexdesk-persist` and client behavior in `hexdesk-market`. |
| ~~`wfm_queue.rs`~~ | move | Completed: queue commands live in `commands/market.rs`; the rate-limited worker, price persistence, and event publication live in `runtime/market/queue.rs`. | Removed; market query supervision and adapters remain grouped by role. |
| ~~`wfm_top.rs`~~ | move | Completed: scan supervision, progress, image backfill, disk cache, and refresh live in `runtime/market/top.rs`; the command lives in `commands/market.rs`. | Market types remain in `hexdesk-market`; application I/O in `runtime/market/mod.rs`; thin adapter in `commands/market.rs`. |
| `windows/state.rs` | keep | Persists and restores Tauri window geometry using platform monitor data. | Remains the window-state integration, delegating pure placement to `hexdesk-platform`. |
| ~~`worldstate.rs`~~ | move | Completed: the command lives in `commands/worldstate.rs`, refresh and names storage in `runtime/worldstate.rs`, and the in-memory published state in `app/state.rs`; the news answer check moved to `hexdesk-worldstate`. | `hexdesk-worldstate` plus cache service; thin adapter in `commands/worldstate.rs`. |

## Placement rules

- Every `#[tauri::command]` lives in `commands/`; `app/mod.rs` registers them.
- `runtime/` and `windows/` never import from `commands/`.

## Compatibility and duplicate state

- Tauri command names and payloads are the compatibility boundary. Moving an
  adapter must not rename its function until a separate frontend migration exists.
- `AppState` is grouped into one handle per capability, but the handles still
  hold in-memory snapshots (quantities, mods, crafting, prices, auction ids)
  that the owning crates could serve.
- The provider disk caches, refresh schedules, item resolver, and WFM client are
  transitional implementations, not application-shell responsibilities. The
  cache status registry now lives in `hexdesk-data`, and the former
  backend-local database has moved behind `hexdesk-persist::Database`.
- Global path, capture, overlay, testing, cache, and OCR state should become owned
  service state so startup can construct and supervise it explicitly.

## Migration order

1. **Completed:** establish the shell (`app`, `commands`, `runtime`, `windows`)
   without changing command names or behavior.
2. **Completed:** move SQLite repositories and migrations into `hexdesk-persist`
   so services receive a repository handle instead of a raw connection.
3. Move source clients, cache policy, and refresh jobs into their owning crates.
4. Move observation, log-watching, capture, OCR, and overlay workers behind service
   APIs, then reduce `AppState` to those handles.
5. Delete pass-through and duplicate modules, split characterization tests between
   owning crates, and perform the full application smoke pass.
