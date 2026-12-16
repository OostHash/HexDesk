use std::path::Path;

/// Shipped with the app, so the Tauri configuration needs it to exist. The
/// desktop build writes the real list before it compiles.
const LICENCES: &str = "resources/THIRD-PARTY-LICENCES.txt";

fn main() {
    if !Path::new(LICENCES).exists() {
        std::fs::write(
            LICENCES,
            "A development build has no list. Create it with `pnpm build` and `pnpm licences`.\n",
        )
        .expect("the resources folder is writable");
    }
    tauri_build::build()
}
