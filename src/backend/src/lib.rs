//! The HexDesk desktop app. The modules are described in `app`, `commands`,
//! `runtime` and `windows`.

mod app;
mod commands;
mod runtime;
mod windows;

pub fn run() {
    app::run();
}
