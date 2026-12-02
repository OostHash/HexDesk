use std::collections::{HashMap, HashSet};

use hexdesk_blob::{ArchonShard, BlobInventory, BlobPendingRecipe, ModCount};

use crate::modular_component_path;

/// A Foundry job ready for the application and frontend.
#[derive(Debug, serde::Serialize, Clone, PartialEq, Eq)]
pub struct CraftingJob {
    pub unique_name: String,
    pub item_name: String,
    pub completion_ms: i64,
}

/// Mutable observation state updated by a complete account blob.
pub struct ObservedState<'a> {
    pub known: &'a mut HashMap<String, i64>,
    pub unique_stable: &'a mut HashMap<String, u8>,
    pub confirmed_unique: &'a mut HashSet<String>,
    pub known_mods: &'a mut HashMap<String, ModCount>,
    pub socketed_shards: &'a mut HashMap<String, Vec<ArchonShard>>,
    pub forma_counts: &'a mut HashMap<String, u32>,
    pub mastery_rank: &'a mut Option<u32>,
    pub mastery_data: &'a mut HashMap<String, u32>,
    pub consumed_suits: &'a mut Vec<String>,
    pub pending_recipes: &'a mut Vec<BlobPendingRecipe>,
}

/// Replaces observation state with what a complete account blob says.
pub fn apply_blob_inventory(
    blob: &BlobInventory,
    state: &mut ObservedState<'_>,
    path_aliases: &HashMap<String, String>,
    stackable_paths: &HashSet<String>,
) {
    state.known.clear();
    state
        .known
        .insert("/_currency/Credits".to_string(), blob.credits);
    state.known.insert("/_currency/Endo".to_string(), blob.endo);
    state.known.insert(
        "/_currency/Platinum".to_string(),
        blob.platinum - blob.free_platinum,
    );
    state
        .known
        .insert("/_currency/PlatinumGift".to_string(), blob.free_platinum);

    for entry in &blob.stackable_items {
        state
            .known
            .insert(entry.item_type.clone(), entry.item_count);
    }

    state.unique_stable.clear();
    state.confirmed_unique.clear();
    state.socketed_shards.clear();
    state.forma_counts.clear();
    for entry in &blob.unique_items {
        // Modular items use their component identity because that is also how
        // stored player state remains stable across wrapper types.
        let canonical = modular_component_path(entry)
            .or_else(|| path_aliases.get(entry.item_type.as_str()).cloned())
            .unwrap_or_else(|| entry.item_type.clone());
        if blob.consumed_suits.contains(&canonical) {
            continue;
        }
        if stackable_paths.contains(&canonical) {
            *state.known.entry(canonical).or_insert(0) += 1;
            continue;
        }
        state.unique_stable.insert(canonical.clone(), 4);
        state.confirmed_unique.insert(canonical.clone());
        if !entry.archon_shards.is_empty() {
            state
                .socketed_shards
                .insert(canonical.clone(), entry.archon_shards.clone());
        }
        if entry.polarized > 0 {
            state.forma_counts.insert(canonical, entry.polarized);
        }
    }

    state.known_mods.clear();
    state.known_mods.extend(blob.mods.clone());
    for riven in &blob.rivens {
        let copies = state.known_mods.entry(riven.item_type.clone()).or_default();
        copies.total += i64::from(riven.count);
        *copies.by_rank.entry(riven.mod_rank).or_insert(0) += i64::from(riven.count);
    }

    for (path, &count) in blob.flavour_items.iter().chain(blob.weapon_skins.iter()) {
        state.known.insert(path.clone(), count);
    }

    *state.mastery_rank = Some(blob.mastery_level);
    state.mastery_data.extend(blob.mastery_data.clone());
    *state.consumed_suits = blob.consumed_suits.clone();
    for suit in state.consumed_suits.iter() {
        state.confirmed_unique.remove(suit);
        state.unique_stable.remove(suit);
    }
    *state.pending_recipes = blob.pending_recipes.clone();
}

/// Gives pending recipes display names without changing their identity.
pub fn crafting_jobs(
    recipes: &[BlobPendingRecipe],
    display_names: &HashMap<String, String>,
) -> Vec<CraftingJob> {
    recipes
        .iter()
        .map(|recipe| {
            let item_name = display_names
                .get(&recipe.item_type)
                .cloned()
                .unwrap_or_else(|| {
                    recipe
                        .item_type
                        .split('/')
                        .next_back()
                        .unwrap_or("?")
                        .to_string()
                });
            CraftingJob {
                unique_name: recipe.item_type.clone(),
                item_name,
                completion_ms: recipe.completion_ms,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{apply_blob_inventory, crafting_jobs, ObservedState};
    use hexdesk_blob::{
        ArchonShard, BlobInventory, BlobPendingRecipe, BlobStackableEntry, BlobUniqueEntry,
        ModCount,
    };
    use std::collections::{HashMap, HashSet};

    #[test]
    fn complete_blob_replaces_observed_counts_and_recipes() {
        let blob = BlobInventory {
            credits: 12,
            endo: 34,
            platinum: 56,
            free_platinum: 7,
            mastery_level: 8,
            stackable_items: vec![BlobStackableEntry {
                item_type: "/Lotus/Resource/Test".into(),
                item_count: 9,
                sockets: None,
            }],
            mods: HashMap::from([(
                "/Lotus/Mod/Test".into(),
                ModCount {
                    total: 2,
                    by_rank: HashMap::from([(0, 2)]),
                },
            )]),
            pending_recipes: vec![BlobPendingRecipe {
                item_type: "/Lotus/Recipe/Test".into(),
                completion_ms: 123,
            }],
            ..BlobInventory::default()
        };

        let mut known = HashMap::from([("stale".into(), 1)]);
        let mut unique_stable = HashMap::new();
        let mut confirmed_unique = HashSet::new();
        let mut known_mods = HashMap::new();
        let mut socketed_shards = HashMap::new();
        let mut forma_counts = HashMap::new();
        let mut mastery_rank = None;
        let mut mastery_data = HashMap::new();
        let mut consumed_suits = Vec::new();
        let mut pending_recipes = Vec::new();
        apply_blob_inventory(
            &blob,
            &mut ObservedState {
                known: &mut known,
                unique_stable: &mut unique_stable,
                confirmed_unique: &mut confirmed_unique,
                known_mods: &mut known_mods,
                socketed_shards: &mut socketed_shards,
                forma_counts: &mut forma_counts,
                mastery_rank: &mut mastery_rank,
                mastery_data: &mut mastery_data,
                consumed_suits: &mut consumed_suits,
                pending_recipes: &mut pending_recipes,
            },
            &HashMap::new(),
            &HashSet::new(),
        );

        assert!(!known.contains_key("stale"));
        assert_eq!(known["/_currency/Platinum"], 49);
        assert_eq!(known["/Lotus/Resource/Test"], 9);
        assert_eq!(known_mods["/Lotus/Mod/Test"].total, 2);
        assert_eq!(mastery_rank, Some(8));
        assert_eq!(pending_recipes, blob.pending_recipes);
    }

    #[test]
    fn crafting_jobs_use_catalogue_name_or_path_fallback() {
        let recipes = vec![
            BlobPendingRecipe {
                item_type: "/Lotus/Recipe/Known".into(),
                completion_ms: 1,
            },
            BlobPendingRecipe {
                item_type: "/Lotus/Recipe/Unknown".into(),
                completion_ms: 2,
            },
        ];
        let jobs = crafting_jobs(
            &recipes,
            &HashMap::from([(recipes[0].item_type.clone(), "Known item".into())]),
        );
        assert_eq!(jobs[0].item_name, "Known item");
        assert_eq!(jobs[1].item_name, "Unknown");
    }

    #[test]
    fn unique_items_apply_aliases_consumed_suits_and_stackable_overrides() {
        let unique = |item_type: &str, polarized, archon_shards| BlobUniqueEntry {
            item_type: item_type.into(),
            section: "Suits".into(),
            polarized,
            xp: 0,
            item_name: None,
            pet_name: None,
            focus_lens: None,
            archon_shards,
            modular_parts: Vec::new(),
        };
        let blob = BlobInventory {
            unique_items: vec![
                unique(
                    "/Lotus/Alias",
                    2,
                    vec![ArchonShard {
                        upgrade_type: "/Lotus/Shard/Test".into(),
                        color: "ACC_CRIMSON".into(),
                    }],
                ),
                unique("/Lotus/Consumed", 0, Vec::new()),
                unique("/Lotus/StackableUnique", 0, Vec::new()),
            ],
            consumed_suits: vec!["/Lotus/Consumed".into()],
            ..BlobInventory::default()
        };

        let mut known = HashMap::new();
        let mut unique_stable = HashMap::new();
        let mut confirmed_unique = HashSet::new();
        let mut known_mods = HashMap::new();
        let mut socketed_shards = HashMap::new();
        let mut forma_counts = HashMap::new();
        let mut mastery_rank = None;
        let mut mastery_data = HashMap::new();
        let mut consumed_suits = Vec::new();
        let mut pending_recipes = Vec::new();
        apply_blob_inventory(
            &blob,
            &mut ObservedState {
                known: &mut known,
                unique_stable: &mut unique_stable,
                confirmed_unique: &mut confirmed_unique,
                known_mods: &mut known_mods,
                socketed_shards: &mut socketed_shards,
                forma_counts: &mut forma_counts,
                mastery_rank: &mut mastery_rank,
                mastery_data: &mut mastery_data,
                consumed_suits: &mut consumed_suits,
                pending_recipes: &mut pending_recipes,
            },
            &HashMap::from([("/Lotus/Alias".into(), "/Lotus/Canonical".into())]),
            &HashSet::from(["/Lotus/StackableUnique".into()]),
        );

        assert!(confirmed_unique.contains("/Lotus/Canonical"));
        assert!(!confirmed_unique.contains("/Lotus/Consumed"));
        assert_eq!(known["/Lotus/StackableUnique"], 1);
        assert_eq!(forma_counts["/Lotus/Canonical"], 2);
        assert_eq!(socketed_shards["/Lotus/Canonical"].len(), 1);
    }
}
