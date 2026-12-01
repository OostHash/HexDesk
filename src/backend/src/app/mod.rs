mod bootstrap;
pub(crate) mod runtime;
pub(crate) mod setup;
pub(crate) mod state;
pub(crate) mod window;

use crate::{
    captures, catalogue, credentials, diagnostics, image_cache, item_details, lifecycle, locale,
    market, monitor, ocr, overlay_key, overlays, paths, player, pricing, rivens, settings,
    single_instance, stats, syndicates, trade_log, tray, updater, wfm_commands, wfm_queue, wfm_top,
    worldstate,
};

pub(crate) fn run() {
    // A second process must not touch files or windows owned by the active app.
    if !single_instance::claim() {
        return;
    }
    // Resolve the development or installed root before any application path.
    paths::init_root();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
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
            catalogue::get_all_items,
            item_details::get_item_view,
            item_details::get_item_summaries,
            item_details::get_relic_sources,
            item_details::get_card_meta,
            catalogue::get_items_by_paths,
            catalogue::get_current_quantities,
            catalogue::get_player_name,
            catalogue::get_item_list_status,
            catalogue::fetch_item_list,
            stats::get_change_log,
            stats::get_tracked_items,
            stats::add_tracked_item,
            stats::remove_tracked_item,
            stats::get_item_snapshots,
            trade_log::get_trades,
            trade_log::add_trade,
            monitor::clear_cache,
            settings::load_settings,
            settings::save_settings,
            ocr::set_ocr_models,
            lifecycle::force_quit,
            catalogue::get_weapon_catalog,
            catalogue::get_craftable_items,
            catalogue::get_recipes_bulk,
            wfm_commands::fetch_wfm_items,
            wfm_queue::start_wfm_queue,
            wfm_queue::wfm_queue_prices,
            wfm_queue::wfm_queue_price_priority,
            wfm_queue::wfm_get_cached_prices,
            wfm_top::get_wfm_top_items,
            wfm_commands::get_item_price,
            pricing::refresh_bulk_prices,
            pricing::get_item_prices,
            updater::check_for_update,
            updater::install_update,
            lifecycle::factory_reset,
            wfm_commands::wfm_set_status,
            rivens::save_riven_roll,
            rivens::get_saved_riven_rolls,
            rivens::delete_saved_riven_roll,
            rivens::rename_saved_riven_roll,
            rivens::get_riven_weapons,
            rivens::reload_riven_database,
            rivens::analyze_riven,
            wfm_commands::wfm_get_item_orders,
            wfm_commands::wfm_get_item_statistics,
            wfm_commands::wfm_refresh_token,
            wfm_commands::wfm_set_jwt,
            wfm_commands::wfm_get_jwt,
            credentials::wfm_save_credentials,
            credentials::wfm_load_credentials,
            wfm_commands::wfm_login,
            wfm_commands::wfm_logout,
            wfm_commands::wfm_get_session,
            wfm_commands::wfm_fetch_status,
            wfm_commands::wfm_get_orders,
            wfm_commands::wfm_get_item_info,
            wfm_commands::wfm_create_order,
            wfm_commands::wfm_update_order,
            wfm_commands::wfm_delete_order,
            wfm_commands::wfm_close_order,
            wfm_commands::wfm_create_riven_auction,
            wfm_commands::wfm_switch_riven_type,
            wfm_commands::wfm_get_my_riven_auctions,
            wfm_commands::wfm_delete_auction,
            wfm_commands::wfm_update_auction,
            wfm_commands::wfm_set_auction_visible,
            monitor::get_rivens,
            rivens::get_weapon_dispositions,
            syndicates::get_syndicate_stores,
            syndicates::get_research_lab_stores,
            worldstate::fetch_worldstate,
            overlays::window::get_warframe_window_rect,
            overlays::reward::get_pending_relic_rewards,
            diagnostics::log_relic_fe,
            overlays::window::show_overlay_window,
            overlays::window::move_overlay_offscreen,
            overlays::window::overlay_window_ready,
            overlays::window::park_overlay_status_window,
            overlays::window::hide_riven_window,
            overlays::window::overlay_dropped,
            image_cache::get_img_cache_dir,
            image_cache::prewarm_image_cache,
            diagnostics::export_diagnostics,
            overlays::test_report_flows,
            overlays::export_test_report,
            overlays::discard_test_report,
            diagnostics::show_diagnostics_export,
            diagnostics::get_recent_logs,
            diagnostics::remove_logs,
            runtime::start_monitor,
            monitor::stop_monitor,
            monitor::poke_scan,
            monitor::set_relic_pick_enabled,
            monitor::set_riven_enabled,
            monitor::set_overlay_manual,
            captures::set_overlay_areas,
            monitor::set_relic_reward_enabled,
            monitor::set_overlays_enabled,
            monitor::get_monitor_status,
            locale::get_system_locale,
            catalogue::get_current_crafting,
            overlays::window::show_relic_pick_window,
            overlays::window::park_relic_pick_window,
            overlays::window::show_overlay_status_window,
            overlay_key::set_overlay_key,
            overlay_key::set_overlay_key_capture,
            overlay_key::set_testing_keys,
            overlays::overlay_rendered,
            overlays::overlay_closed,
            overlays::check_riven,
            overlays::show_riven_window,
            player::get_reward_cards,
            captures::get_capture,
            captures::set_overlay_screenshot,
            catalogue::get_relics,
            catalogue::get_prime_sets,
            market::get_market_items,
            pricing::get_cache_statuses,
            pricing::refresh_all_caches,
            tray::hide_main_window,
        ])
        .on_window_event(window::handle)
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
