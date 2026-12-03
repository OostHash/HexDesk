//! The export requests and where they may go.
//!
//! Everything comes from `content.warframe.com` over HTTPS, without
//! redirects. `origin.warframe.com` serves the index too but refuses the
//! export files, so it is not used.

use hexdesk_model::{Request, SourcePolicy, MIB};

use crate::index::ExportFile;

/// Where the export lives.
pub(crate) const BASE: &str = "https://content.warframe.com/PublicExport";

/// The English index.
pub fn index() -> Request {
    Request::get(format!("{BASE}/index_en.txt.lzma"))
}

/// An export file the index names. The hash is part of the address: a file
/// changes its address whenever its contents change.
pub fn file(file: &ExportFile) -> Request {
    Request::get(format!("{BASE}/Manifest/{}!{}", file.name, file.hash))
}

/// The policies for the index (under a kilobyte), the export files (the image
/// manifest is about 4 MB) and the images (a few hundred kilobytes each).
pub fn source_policies() -> Vec<SourcePolicy> {
    let host = "content.warframe.com";
    vec![
        SourcePolicy::new(
            "Public Export index",
            host,
            Some("/PublicExport/index_"),
            MIB / 16,
        ),
        SourcePolicy::new(
            "Public Export files",
            host,
            Some("/PublicExport/Manifest/"),
            32 * MIB,
        ),
        SourcePolicy::new(
            "Public Export images",
            host,
            Some("/PublicExport/Lotus/"),
            2 * MIB,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::ContentHash;

    fn policy_for(url: &str) -> SourcePolicy {
        source_policies()
            .into_iter()
            .filter(|p| p.covers(url))
            .max_by_key(|p| p.path_prefix.as_deref().map_or(0, str::len))
            .unwrap_or_else(|| panic!("no policy covers {url}"))
    }

    #[test]
    fn every_request_has_its_own_policy() {
        let manifest = ExportFile {
            name: "ExportManifest.json".into(),
            hash: ContentHash::parse("00_y10Y6QId+-io-dCB3GMEmg").unwrap(),
        };
        assert_eq!(
            file(&manifest).url,
            "https://content.warframe.com/PublicExport/Manifest/ExportManifest.json!00_y10Y6QId+-io-dCB3GMEmg"
        );
        assert_eq!(policy_for(&index().url).name, "Public Export index");
        assert_eq!(policy_for(&file(&manifest).url).name, "Public Export files");
        assert_eq!(
            policy_for(
                "https://content.warframe.com/PublicExport/Lotus/Interface/Icons/A.png!00_x"
            )
            .name,
            "Public Export images"
        );
        // No redirects anywhere.
        for policy in source_policies() {
            assert!(policy.redirect_targets.is_empty());
        }
    }
}
