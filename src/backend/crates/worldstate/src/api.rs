//! The requests the worldstate is built from.

use hexdesk_model::{Request, SourcePolicy, MIB};

/// Where the worldstate requests may go and how much each may send.
pub fn source_policies() -> Vec<SourcePolicy> {
    vec![
        SourcePolicy::new(
            "worldstate",
            "api.warframe.com",
            Some("/cdn/worldState.php"),
            8 * MIB,
        ),
        SourcePolicy::new(
            "WFCD worldstate data",
            "raw.githubusercontent.com",
            Some("/WFCD/warframe-worldstate-data/"),
            8 * MIB,
        ),
        SourcePolicy::new(
            "Steam news",
            "api.steampowered.com",
            Some("/ISteamNews/"),
            MIB,
        ),
        // About 2 KB.
        SourcePolicy::new(
            "browse.wf bounty cycle",
            "oracle.browse.wf",
            Some("/bounty-cycle"),
            64 * 1024,
        ),
        // About 100 KB.
        SourcePolicy::new(
            "browse.wf Steel Path Incursions",
            "browse.wf",
            Some("/sp-incursions.txt"),
            MIB,
        ),
        // About 960 KB.
        SourcePolicy::new(
            "browse.wf arbitrations",
            "browse.wf",
            Some("/arbys.txt"),
            4 * MIB,
        ),
    ]
}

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

/// The current bounties of the Zariman, Cavia and the Hex, from browse.wf.
pub fn bounty_cycle() -> Request {
    Request::get("https://oracle.browse.wf/bounty-cycle")
}

/// The Steel Path Incursions of every day, from browse.wf.
pub fn incursions() -> Request {
    Request::get("https://browse.wf/sp-incursions.txt")
}

/// The arbitration of every hour, from browse.wf.
pub fn arbitrations() -> Request {
    Request::get("https://browse.wf/arbys.txt")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_worldstate_url_has_a_source_policy() {
        let policies = source_policies();
        for request in [
            worldstate(),
            languages(),
            sol_nodes(),
            news(),
            bounty_cycle(),
            incursions(),
            arbitrations(),
        ] {
            assert!(
                policies.iter().any(|p| p.covers(&request.url)),
                "{}",
                request.url
            );
        }
    }
}
