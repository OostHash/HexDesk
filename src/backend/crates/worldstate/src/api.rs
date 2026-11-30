//! The requests the worldstate is built from.

use hexdesk_model::Request;

/// The worldstate DE publishes for the game.
pub fn worldstate() -> Request {
    Request::get("https://api.warframe.com/cdn/worldState.php")
}

/// English text by language path, from WFCD.
pub fn languages() -> Request {
    Request::get(
        "https://raw.githubusercontent.com/WFCD/warframe-worldstate-data/master/data/languages.json",
    )
}

/// The solar nodes by id, from WFCD.
pub fn sol_nodes() -> Request {
    Request::get(
        "https://raw.githubusercontent.com/WFCD/warframe-worldstate-data/master/data/solNodes.json",
    )
}

/// The latest Warframe news on Steam (app 230410).
pub fn news() -> Request {
    Request::get(
        "https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/?appid=230410&count=10&maxlength=500&format=json",
    )
}
