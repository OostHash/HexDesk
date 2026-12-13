//! The image schema: which icon HexDesk shows for an item and where it may
//! come from, best source first.
//!
//! Only items in the catalogue have an icon, and only the sources listed
//! here are ever asked for one:
//!
//! 1. Digital Extremes' Public Export, by the item's `uniqueName`. Its file
//!    is checked against the MD5 the manifest names.
//! 2. WFCD's copy on the item-image CDN, by the catalogue's `imageName`.
//!
//! Platinum and Credits are in neither, so HexDesk ships their icons itself
//! ([`bundled`]).
//!
//! A source whose image is blank (see [`crate::is_blank`]) counts as
//! missing, so the next one is tried; when none has an image the app shows
//! its own fallback.

use hexdesk_export::{Manifest, Texture};

use crate::source::{is_plain_name, url};

/// Items HexDesk shows that are no item in the export, with the export icon
/// they use. The game shows Endo with this one.
const ALIASES: &[(&str, &str)] = &[(
    "/_currency/Endo",
    "/Lotus/Interface/Icons/StoreIcons/Currency/EndoIconRenderLarge.png",
)];

/// Icons HexDesk ships, for items no source has an icon for. Hollars and Bits
/// are no items of their own: the game shows Credits that way in Höllvania and
/// on Fornax, and the frontend asks for the icon of the name the user chose.
const BUNDLED: &[(&str, &[u8])] = &[
    (
        "/_currency/Platinum",
        include_bytes!("../assets/platinum.webp"),
    ),
    (
        "/_currency/PlatinumGift",
        include_bytes!("../assets/platinum-gift.webp"),
    ),
    (
        "/_currency/Credits",
        include_bytes!("../assets/credits.webp"),
    ),
    (
        "/_currency/Hollars",
        include_bytes!("../assets/hollars.webp"),
    ),
    ("/_currency/Bits", include_bytes!("../assets/bits.webp")),
];

/// The icon HexDesk ships for `unique_name`, if it ships one. It is used
/// before any source.
pub fn bundled(unique_name: &str) -> Option<&'static [u8]> {
    BUNDLED
        .iter()
        .find(|(name, _)| *name == unique_name)
        .map(|(_, bytes)| *bytes)
}

/// One place an icon may come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// An icon in the Public Export.
    Export(Texture),
    /// WFCD's copy, by its plain image file name.
    Wfcd(String),
}

impl Source {
    /// Where the image is downloaded from.
    pub fn url(&self) -> String {
        match self {
            Source::Export(texture) => texture.url(),
            Source::Wfcd(name) => url(name),
        }
    }

    /// The file the image is cached as. An export image is named by its
    /// hash, so a changed icon gets a new file and items that share an icon
    /// share the file; a WFCD image keeps its own name.
    pub fn cache_name(&self) -> String {
        match self {
            Source::Export(texture) => {
                format!("{}.{}", texture.hash().to_hex(), texture.extension())
            }
            Source::Wfcd(name) => name.clone(),
        }
    }

    /// Whether `bytes` are the file this source names. Only the export says
    /// which file it serves.
    pub fn verifies(&self, bytes: &[u8]) -> bool {
        match self {
            Source::Export(texture) => texture.hash().matches(bytes),
            Source::Wfcd(_) => true,
        }
    }
}

/// The sources of an item's icon, best first; empty when no source has one.
/// `image_name` is the catalogue's WFCD image name, and `manifest` the last
/// valid image manifest, if there is one yet.
pub fn sources(
    unique_name: &str,
    image_name: Option<&str>,
    manifest: Option<&Manifest>,
) -> Vec<Source> {
    let mut sources = Vec::new();
    if let Some(manifest) = manifest {
        let alias = ALIASES
            .iter()
            .find(|(name, _)| *name == unique_name)
            .and_then(|(_, path)| manifest.texture_at(path));
        if let Some(texture) = alias.or_else(|| manifest.texture(unique_name)) {
            sources.push(Source::Export(texture.clone()));
        }
    }
    if let Some(name) = image_name.filter(|name| is_plain_name(name)) {
        sources.push(Source::Wfcd(name.to_string()));
    }
    sources
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexdesk_export::{parse_manifest, ContentHash, MIN_TEXTURES};

    const HASH: &str = "00_kAFQmDzST7DWlj99KOF-cg";

    /// A whole manifest with `extra` entries besides the filler.
    fn manifest(extra: &[(&str, &str)]) -> Manifest {
        let mut entries: Vec<String> = (0..MIN_TEXTURES)
            .map(|i| {
                format!(
                    r#"{{"uniqueName":"/Lotus/Filler/Item{i}","textureLocation":"/Lotus/Icons/Filler{i}.png!{HASH}"}}"#
                )
            })
            .collect();
        for (unique_name, path) in extra {
            entries.push(format!(
                r#"{{"uniqueName":"{unique_name}","textureLocation":"{path}!{HASH}"}}"#
            ));
        }
        let json = format!(r#"{{"Manifest":[{}]}}"#, entries.join(","));
        parse_manifest(json.as_bytes(), &ContentHash::of(json.as_bytes()))
            .unwrap()
            .0
    }

    #[test]
    fn the_export_comes_first_and_wfcd_second() {
        let manifest = manifest(&[("/Lotus/Weapons/Aeolak", "/Lotus/Icons/Aeolak.png")]);
        let found = sources(
            "/Lotus/Weapons/Aeolak",
            Some("Aeolak.webp"),
            Some(&manifest),
        );
        assert_eq!(found.len(), 2);
        assert_eq!(
            found[0].url(),
            format!("https://content.warframe.com/PublicExport/Lotus/Icons/Aeolak.png!{HASH}")
        );
        assert_eq!(
            found[0].cache_name(),
            "900150983cd24fb0d6963f7d28e17f72.png"
        );
        assert!(found[0].verifies(b"abc"));
        assert!(!found[0].verifies(b"abd"));
        assert_eq!(found[1], Source::Wfcd("Aeolak.webp".into()));
        assert_eq!(
            found[1].url(),
            "https://cdn.warframestat.us/img/Aeolak.webp"
        );
    }

    #[test]
    fn without_a_manifest_only_wfcd_is_asked() {
        assert_eq!(
            sources("/Lotus/Weapons/Aeolak", Some("Aeolak.webp"), None),
            vec![Source::Wfcd("Aeolak.webp".into())]
        );
    }

    #[test]
    fn endo_uses_the_icon_the_game_shows_for_it() {
        let manifest = manifest(&[(
            "/Lotus/Upgrades/Mods/FusionBundles/CommonFusionBundle",
            "/Lotus/Interface/Icons/StoreIcons/Currency/EndoIconRenderLarge.png",
        )]);
        let found = sources("/_currency/Endo", Some("/endo.webp"), Some(&manifest));
        let [Source::Export(texture)] = found.as_slice() else {
            panic!("{found:?}");
        };
        assert_eq!(
            texture.path(),
            "/Lotus/Interface/Icons/StoreIcons/Currency/EndoIconRenderLarge.png"
        );
        // Not in this manifest, and its image name is no plain WFCD name.
        let bare = self::manifest(&[]);
        assert!(sources("/_currency/Endo", Some("/endo.webp"), Some(&bare)).is_empty());
    }

    #[test]
    fn platinum_and_credits_icons_are_bundled_whole_images() {
        for name in [
            "/_currency/Platinum",
            "/_currency/PlatinumGift",
            "/_currency/Credits",
            "/_currency/Hollars",
            "/_currency/Bits",
        ] {
            let bytes = bundled(name).unwrap();
            assert_eq!(crate::check(bytes), Ok("image/webp"), "{name}");
            assert_eq!(crate::is_blank(bytes), Ok(false), "{name}");
            assert_eq!(crate::is_glyph(bytes), Ok(false), "{name}");
        }
        assert!(bundled("/_currency/Endo").is_none());
    }

    #[test]
    fn an_item_without_any_source_has_none() {
        let manifest = manifest(&[]);
        assert!(sources("/Lotus/Types/Unknown", None, Some(&manifest)).is_empty());
        assert!(sources("/Lotus/Types/Unknown", Some("../x.png"), None).is_empty());
    }
}
