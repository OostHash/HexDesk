mod app;
#[cfg(test)]
mod baseline_tests;
mod commands;
mod log_watcher;
mod runtime;
mod wfm;
mod windows;

pub fn run() {
    app::run();
}
