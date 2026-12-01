mod app;
#[cfg(test)]
mod baseline_tests;
mod blob_capture;
mod cache;
mod captures;
mod catalogue;
mod commands;
mod diagnostics;
mod game_watch;
mod image_cache;
mod inventory_state;
mod log_watcher;
mod market;
mod mem_regions;
mod memory_scanner;
mod monitor;
mod net;
mod ocr;
mod overlay_key;
mod overlays;
mod pricing;
mod refresh;
mod relic_pick;
mod resolver;
mod reward_watcher;
mod rivens;
mod runtime;
mod testing;
mod wfcd;
mod wfm;
mod wfm_queue;
mod wfm_top;
mod windows;
mod worldstate;

pub fn run() {
    app::run();
}
