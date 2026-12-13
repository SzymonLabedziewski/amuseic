pub mod artwork;
pub mod i18n;
pub mod library_search;
pub mod logging;
pub mod models;
pub mod resource_map;
pub mod router;

pub const DEFAULT_STOREFRONT: &str = "us";
pub const RESTRICTED_STOREFRONTS: &[&str] = &[
    "br", "ch", "gt", "hu", "id", "in", "it", "kr", "la", "lt", "my", "ru", "sg", "tr",
];

pub fn is_restricted_storefront(storefront: &str) -> bool {
    let lower = storefront.trim().to_ascii_lowercase();
    RESTRICTED_STOREFRONTS.iter().any(|&sf| sf == lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restricted_storefront_list_matches_spec() {
        for sf in [
            "br", "ch", "gt", "hu", "id", "in", "it", "kr", "la", "lt", "my", "ru", "sg", "tr",
        ] {
            assert!(
                is_restricted_storefront(sf),
                "expected {sf} to be restricted"
            );
            assert!(is_restricted_storefront(&sf.to_ascii_uppercase()));
        }
        assert!(!is_restricted_storefront("us"));
        assert!(!is_restricted_storefront("gb"));
        assert!(!is_restricted_storefront("jp"));
    }
}
