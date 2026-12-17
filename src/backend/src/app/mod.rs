//! The application shell: builds the state, registers the plugins and the
//! Tauri commands, and runs the app.

mod bootstrap;
pub(crate) mod clock;
pub(crate) mod events;
pub(crate) mod logging;
pub(crate) mod net;
pub(crate) mod paths;
pub(crate) mod setup;
pub(crate) mod single_instance;
pub(crate) mod state;

use crate::{commands, windows};

/// Ends the process at once. `exit` skips destructors, so the log is written
/// out first.
pub(crate) fn exit() -> ! {
    logging::shutdown();
    std::process::exit(0);
}

pub(crate) fn run() {
    // A second process must not touch files or windows owned by the active app.
    if !single_instance::claim() {
        return;
    }
    // Resolve the development or installed root before any application path.
    paths::init_root();

    tauri::Builder::default()
        .plugin(
            // Links open only through the frontend's checked `openExternal`.
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_snap_layout::init()
                .button_id("window-maximize-button")
                .build(),
        )
        .manage(bootstrap::state())
        .setup(setup::run)
        .invoke_handler(tauri::generate_handler![
            commands::items::get_all_items,
            commands::items::get_item_view,
            commands::items::get_item_summaries,
            commands::items::get_listed_items,
            commands::items::get_inventory_counts,
            commands::items::get_mod_group_counts,
            commands::items::get_relic_sources,
            commands::items::get_card_meta,
            commands::items::get_items_by_paths,
            commands::player::get_current_quantities,
            commands::player::get_player_name,
            commands::items::get_item_list_status,
            commands::catalogue::fetch_item_list,
            commands::catalogue::clear_catalogue,
            commands::stats::get_change_log,
            commands::stats::get_tracked_items,
            commands::stats::add_tracked_item,
            commands::stats::remove_tracked_item,
            commands::stats::get_trade_report,
            commands::stats::get_recent_changes,
            commands::stats::get_snapshot_report,
            commands::trades::add_trade,
            commands::scan::clear_cache,
            commands::settings::load_settings,
            commands::settings::save_settings,
            commands::settings::set_ocr_models,
            commands::settings::get_ocr_model_status,
            commands::settings::remove_ocr_models,
            commands::settings::redownload_ocr_models,
            commands::system::force_quit,
            commands::items::get_craftable_items,
            commands::items::get_foundry_progress,
            commands::items::get_building_items,
            commands::items::get_recipes_bulk,
            commands::market::fetch_wfm_items,
            commands::market::start_wfm_queue,
            commands::market::wfm_queue_prices,
            commands::market::wfm_queue_set_prices,
            commands::market::wfm_queue_price_priority,
            commands::market::wfm_get_cached_prices,
            commands::market::get_wfm_top_items,
            commands::market::get_item_price,
            commands::market::refresh_bulk_prices,
            commands::system::check_for_update,
            commands::system::install_update,
            commands::reset::factory_reset,
            commands::system::open_third_party_licences,
            commands::market::wfm_set_status,
            commands::market::wfm_set_keep_status,
            commands::rivens::save_riven_roll,
            commands::rivens::update_saved_riven_roll,
            commands::rivens::get_saved_riven_rolls,
            commands::rivens::delete_saved_riven_roll,
            commands::rivens::rename_saved_riven_roll,
            commands::rivens::get_riven_weapons,
            commands::rivens::reload_riven_database,
            commands::rivens::analyze_riven,
            commands::rivens::get_riven_roll_stats,
            commands::market::wfm_get_item_market,
            commands::market::wfm_refresh_token,
            commands::market::wfm_login,
            commands::market::wfm_logout,
            commands::market::wfm_get_session,
            commands::market::wfm_get_orders,
            commands::market::wfm_get_item_info,
            commands::market::wfm_create_order,
            commands::market::wfm_update_order,
            commands::market::wfm_delete_order,
            commands::market::wfm_close_order,
            commands::market::wfm_revert_listing,
            commands::market::get_whispers,
            commands::market::dismiss_whisper,
            commands::market::dismiss_player_whispers,
            commands::market::clear_whispers,
            commands::market::clear_whisper_revert,
            commands::market::wfm_create_riven_auction,
            commands::market::wfm_switch_riven_type,
            commands::market::wfm_get_my_riven_auctions,
            commands::market::wfm_delete_auction,
            commands::market::wfm_update_auction,
            commands::market::wfm_set_auction_visible,
            commands::scan::get_rivens,
            commands::scan::get_item_upgrades,
            commands::stores::get_syndicate_stores,
            commands::stores::get_research_lab_stores,
            commands::stores::get_vendor_stores,
            commands::worldstate::fetch_worldstate,
            commands::worldstate::get_watched_fissures,
            commands::worldstate::get_bounty_rewards,
            commands::worldstate::get_circuit,
            commands::worldstate::get_activity_rewards,
            commands::worldstate::get_nightwave_standing,
            commands::worldstate::get_nightwave_progress,
            commands::worldstate::get_gift_alerts,
            commands::worldstate::get_invasion_rewards,
            commands::windows::get_warframe_window_rect,
            commands::overlays::get_pending_relic_rewards,
            commands::diagnostics::log_relic_fe,
            commands::diagnostics::log_refused_link,
            commands::windows::show_overlay_window,
            commands::windows::move_overlay_offscreen,
            commands::windows::overlay_window_ready,
            commands::windows::park_overlay_status_window,
            commands::windows::hide_riven_window,
            commands::windows::overlay_dropped,
            commands::images::get_img_cache_dir,
            commands::images::clear_images,
            commands::diagnostics::export_diagnostics,
            commands::testing::test_report_flows,
            commands::testing::export_test_report,
            commands::testing::discard_test_report,
            commands::diagnostics::show_diagnostics_export,
            commands::diagnostics::get_recent_logs,
            commands::diagnostics::remove_logs,
            commands::scan::start_monitor,
            commands::scan::stop_monitor,
            commands::scan::poke_scan,
            commands::overlays::set_relic_pick_enabled,
            commands::overlays::set_riven_enabled,
            commands::overlays::set_overlay_manual,
            commands::captures::set_overlay_areas,
            commands::overlays::set_relic_reward_enabled,
            commands::overlays::set_overlays_enabled,
            commands::scan::get_monitor_status,
            commands::system::get_system_locale,
            commands::player::get_current_crafting,
            commands::windows::show_relic_pick_window,
            commands::windows::park_relic_pick_window,
            commands::windows::show_overlay_status_window,
            commands::overlays::set_overlay_key,
            commands::captures::set_overlay_key_capture,
            commands::testing::set_testing_keys,
            commands::overlays::overlay_rendered,
            commands::overlays::overlay_closed,
            commands::overlays::check_riven,
            commands::windows::show_riven_window,
            commands::player::get_reward_cards,
            commands::player::get_reward_pick,
            commands::captures::get_capture,
            commands::captures::set_overlay_screenshot,
            commands::items::get_relics,
            commands::items::get_relic_counts,
            commands::items::get_fissure_relics,
            commands::items::get_relic_values,
            commands::items::get_drop_rates,
            commands::items::get_prime_sets,
            commands::items::get_set_counts,
            commands::items::get_set_values,
            commands::items::get_sell_from,
            commands::market::get_market_items,
            commands::cache::get_cache_statuses,
            commands::cache::refresh_all_caches,
            commands::windows::hide_main_window,
        ])
        .on_window_event(windows::events::handle)
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
