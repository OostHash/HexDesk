//! The image manifest: which icon each item has.

use std::collections::HashMap;

use serde::Deserialize;

use crate::api::BASE;
use crate::error::ExportError;
use crate::hash::ContentHash;

/// The fewest textures a whole manifest holds. The export lists about 20,000;
/// far fewer means a cut-off or changed file, which must not replace the last
/// valid one.
pub const MIN_TEXTURES: usize = 10_000;

/// The largest manifest read. It is about 4 MB.
const MAX_BYTES: usize = 32 * 1024 * 1024;

/// An item's icon in the export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    path: String,
    hash: ContentHash,
}

impl Texture {
    /// The path in the export, such as
    /// `/Lotus/Interface/Icons/StoreIcons/Currency/Platinum.png`.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The MD5 of the image file.
    pub fn hash(&self) -> ContentHash {
        self.hash
    }

    /// Where the image is downloaded from. The hash is part of the address:
    /// without it the export answers 404.
    pub fn url(&self) -> String {
        format!("{BASE}{}!{}", self.path, self.hash)
    }

    /// `png` or `jpg`.
    pub fn extension(&self) -> &str {
        self.path.rsplit_once('.').map_or("", |(_, ext)| ext)
    }
}

/// The icon of each item, by `uniqueName`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Manifest {
    textures: HashMap<String, Texture>,
}

impl Manifest {
    /// The icon of the item `unique_name`.
    pub fn texture(&self, unique_name: &str) -> Option<&Texture> {
        self.textures.get(unique_name)
    }

    /// The icon at `path`, whichever item uses it: for things HexDesk shows
    /// that are no item in the export, such as Endo as a currency.
    pub fn texture_at(&self, path: &str) -> Option<&Texture> {
        self.textures.values().find(|texture| texture.path == path)
    }

    /// How many items have an icon.
    pub fn len(&self) -> usize {
        self.textures.len()
    }

    /// Whether no item has an icon.
    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }
}

#[derive(Deserialize)]
struct RawManifest {
    #[serde(rename = "Manifest")]
    manifest: Vec<RawEntry>,
}

#[derive(Deserialize)]
struct RawEntry {
    #[serde(rename = "uniqueName")]
    unique_name: String,
    #[serde(rename = "textureLocation")]
    texture_location: String,
}

/// Reads the manifest, which must have the hash `expected` from the index.
/// Entries whose name or path is not plain are left out, and the count of
/// those is returned; a manifest with fewer than [`MIN_TEXTURES`] usable
/// entries is refused.
pub fn parse_manifest(
    bytes: &[u8],
    expected: &ContentHash,
) -> Result<(Manifest, usize), ExportError> {
    if bytes.len() > MAX_BYTES {
        return Err(ExportError::TooLarge {
            what: "image manifest",
            bytes: bytes.len() as u64,
        });
    }
    if !expected.matches(bytes) {
        return Err(ExportError::HashMismatch {
            what: "image manifest".into(),
        });
    }
    let raw: RawManifest = serde_json::from_slice(bytes).map_err(|error| ExportError::Format {
        what: "image manifest",
        reason: error.to_string(),
    })?;
    let mut textures = HashMap::with_capacity(raw.manifest.len());
    let mut skipped = 0;
    for entry in raw.manifest {
        match texture_of(&entry) {
            Some(texture) if is_unique_name(&entry.unique_name) => {
                textures.insert(entry.unique_name, texture);
            }
            _ => skipped += 1,
        }
    }
    if textures.len() < MIN_TEXTURES {
        return Err(ExportError::Incomplete {
            what: "image manifest",
            found: textures.len(),
            min: MIN_TEXTURES,
        });
    }
    Ok((Manifest { textures }, skipped))
}

/// The texture of an entry whose location is a plain `/Lotus/` image path
/// with a hash.
fn texture_of(entry: &RawEntry) -> Option<Texture> {
    let (path, suffix) = entry.texture_location.split_once('!')?;
    let hash = ContentHash::parse(suffix)?;
    is_texture_path(path).then(|| Texture {
        path: path.to_string(),
        hash,
    })
}

/// A path under `/Lotus/` to a PNG or JPEG, of path segments made of letters,
/// digits and `_`, `-`, `.` and `'` only, none of them empty or a dot segment.
/// The path goes into a download URL as it is, so nothing in it may change
/// where the request goes.
fn is_texture_path(path: &str) -> bool {
    let Some(rest) = path.strip_prefix("/Lotus/") else {
        return false;
    };
    (path.ends_with(".png") || path.ends_with(".jpg"))
        && path.len() <= 512
        && rest.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '\''))
        })
}

/// A `uniqueName` as the game writes it: `/Lotus/` and path segments of
/// letters, digits and `_`.
pub(crate) fn is_unique_name(name: &str) -> bool {
    name.strip_prefix("/Lotus/").is_some_and(|rest| {
        name.len() <= 512
            && rest.split('/').all(|segment| {
                !segment.is_empty()
                    && segment
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_')
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest_json(entries: usize, extra: &str) -> String {
        let mut items: Vec<String> = (0..entries)
            .map(|i| {
                format!(
                    r#"{{"uniqueName":"/Lotus/Types/Items/Item{i}","textureLocation":"/Lotus/Interface/Icons/Item{i}.png!00_kAFQmDzST7DWlj99KOF-cg"}}"#
                )
            })
            .collect();
        if !extra.is_empty() {
            items.push(extra.to_string());
        }
        format!(r#"{{"Manifest":[{}]}}"#, items.join(","))
    }

    fn parse(json: &str) -> Result<(Manifest, usize), ExportError> {
        parse_manifest(json.as_bytes(), &ContentHash::of(json.as_bytes()))
    }

    #[test]
    fn a_whole_manifest_maps_items_to_their_icons() {
        let (manifest, skipped) = parse(&manifest_json(MIN_TEXTURES, "")).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(manifest.len(), MIN_TEXTURES);
        let texture = manifest.texture("/Lotus/Types/Items/Item7").unwrap();
        assert_eq!(texture.path(), "/Lotus/Interface/Icons/Item7.png");
        assert_eq!(texture.extension(), "png");
        assert_eq!(
            manifest.texture_at("/Lotus/Interface/Icons/Item7.png"),
            Some(texture)
        );
        assert_eq!(manifest.texture_at("/Lotus/Interface/Icons/None.png"), None);
        assert_eq!(
            texture.url(),
            "https://content.warframe.com/PublicExport/Lotus/Interface/Icons/Item7.png!00_kAFQmDzST7DWlj99KOF-cg"
        );
    }

    #[test]
    fn a_manifest_that_is_not_the_one_the_index_names_is_refused() {
        let json = manifest_json(MIN_TEXTURES, "");
        let other = ContentHash::of(b"something else");
        assert!(matches!(
            parse_manifest(json.as_bytes(), &other),
            Err(ExportError::HashMismatch { .. })
        ));
    }

    #[test]
    fn a_cut_off_manifest_is_refused() {
        assert!(matches!(
            parse(&manifest_json(MIN_TEXTURES - 1, "")),
            Err(ExportError::Incomplete { .. })
        ));
        assert!(matches!(
            parse(r#"{"Manifest":[{"uniqueName""#),
            Err(ExportError::Format { .. })
        ));
    }

    #[test]
    fn entries_with_paths_that_could_change_the_request_are_left_out() {
        for location in [
            "/Lotus/../../secret.png!00_kAFQmDzST7DWlj99KOF-cg",
            "/Lotus/Icons/a.png?x=1!00_kAFQmDzST7DWlj99KOF-cg",
            "/Lotus/Icons/a%2F.png!00_kAFQmDzST7DWlj99KOF-cg",
            "/Lotus//Icons/a.png!00_kAFQmDzST7DWlj99KOF-cg",
            "https://elsewhere.example/a.png!00_kAFQmDzST7DWlj99KOF-cg",
            "/Lotus/Icons/a.exe!00_kAFQmDzST7DWlj99KOF-cg",
            "/Lotus/Icons/a.png",
            "/Lotus/Icons/a.png!00_nothash",
        ] {
            let extra =
                format!(r#"{{"uniqueName":"/Lotus/Types/Odd","textureLocation":"{location}"}}"#);
            let (manifest, skipped) = parse(&manifest_json(MIN_TEXTURES, &extra)).unwrap();
            assert_eq!(skipped, 1, "{location}");
            assert!(manifest.texture("/Lotus/Types/Odd").is_none(), "{location}");
        }
    }

    #[test]
    fn real_texture_paths_are_accepted() {
        assert!(is_texture_path(
            "/Lotus/Interface/Icons/StoreIcons/Cosmetics/Syandanas/VanquishedBanner.png"
        ));
        assert!(is_texture_path(
            "/Lotus/Interface/Icons/Npcs/Ordis's-Icon.v2.jpg"
        ));
        assert!(is_unique_name("/Lotus/Types/Items/MiscItems/Credits"));
        assert!(!is_unique_name("/Lotus/Types/Items/Misc Items"));
    }
}
