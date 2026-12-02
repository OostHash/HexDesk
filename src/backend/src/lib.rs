mod app;
#[cfg(test)]
mod baseline_tests;
mod commands;
mod runtime;
mod windows;

pub fn run() {
    app::run();
}
