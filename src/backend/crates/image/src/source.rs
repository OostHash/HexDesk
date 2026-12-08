//! Where an item image comes from.

/// Base URL of the item-image CDN.
const BASE: &str = "https://cdn.warframestat.us/img/";

/// Characters Windows does not allow in a file name. `:` would also name an
/// alternate data stream of another file.
const FORBIDDEN: &[char] = &['/', '\\', '<', '>', ':', '"', '|', '?', '*'];

/// Names Windows keeps for devices, with any extension: `CON.png` opens the
/// console, not a file.
const DEVICES: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Whether `name` is a plain image file name, so a catalogue value cannot
/// reach outside the cache folder or name anything but a file in it.
pub fn is_plain_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    !name.is_empty()
        && !name.starts_with('.')
        && !name.ends_with(['.', ' '])
        && !name.contains(FORBIDDEN)
        && !name.chars().any(char::is_control)
        && !DEVICES
            .iter()
            .any(|device| stem.eq_ignore_ascii_case(device))
        && name
            .rsplit_once('.')
            .is_some_and(|(_, extension)| matches!(extension, "png" | "jpg" | "jpeg" | "webp"))
}

/// Where item images may come from. The CDN answers with a redirect to the
/// images in the WFCD warframe-items repository on GitHub. One image is a few
/// hundred kilobytes at most.
pub fn source_policy() -> hexdesk_net::SourcePolicy {
    hexdesk_net::SourcePolicy::new(
        "item images",
        "cdn.warframestat.us",
        Some("/img/"),
        2 * hexdesk_net::MIB,
    )
    .redirecting_to(&["raw.githubusercontent.com/wfcd/warframe-items/master/data/img/"])
}

/// The download URL for a plain image name.
pub fn url(name: &str) -> String {
    format!("{BASE}{name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_image_names_are_accepted() {
        assert!(is_plain_name("Aeolak Barrel.webp"));
        assert!(is_plain_name("Foo.png"));
        assert!(is_plain_name("Foo.jpg"));
        assert!(is_plain_name("Foo.jpeg"));
        assert!(!is_plain_name("../secret.png"));
        assert!(!is_plain_name("dir/Foo.png"));
        assert!(!is_plain_name("dir\\Foo.png"));
        assert!(!is_plain_name(".png"));
        assert!(!is_plain_name(""));
        assert!(!is_plain_name("Foo.txt"));
    }

    #[test]
    fn names_windows_treats_specially_are_refused() {
        for name in [
            "CON.png",
            "nul.webp",
            "Com1.jpg",
            "LPT9.png",
            "con .png",
            "a.png:stream",
            "a:b.png",
            "a?.png",
            "a*.png",
            "a<b>.png",
            "a|b.png",
            "a\"b.png",
            "a\tb.png",
            "a\u{0}.png",
            "a.png.",
            "a.png ",
            "%2e%2e%2fsecret.png/",
        ] {
            assert!(!is_plain_name(name), "{name:?}");
        }
        assert!(is_plain_name("Console.png"));
        assert!(is_plain_name("Null Star.png"));
        assert!(is_plain_name("%2e%2e.png"));
    }

    #[test]
    fn an_image_name_becomes_a_cdn_url() {
        assert_eq!(url("Foo.webp"), "https://cdn.warframestat.us/img/Foo.webp");
    }

    #[test]
    fn image_urls_have_a_source_policy() {
        let policy = source_policy();
        assert!(policy.covers(&url("Foo.webp")));
        // Where the CDN redirects image requests.
        assert!(policy.allows_redirect(
            "https://raw.githubusercontent.com/wfcd/warframe-items/master/data/img/Foo.webp"
        ));
        assert!(!policy.allows_redirect("https://raw.githubusercontent.com/other/repo/x.png"));
    }
}
