//! Where an item image comes from.

/// Base URL of the item-image CDN.
const BASE: &str = "https://cdn.warframestat.us/img/";

/// Whether `name` is a plain image file name, so a catalogue value cannot
/// reach outside the cache folder.
pub fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains('/')
        && !name.contains('\\')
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
        4 * hexdesk_net::MIB,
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
