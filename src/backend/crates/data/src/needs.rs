//! What a recipe still takes, worked out from the parts the player owns.
//!
//! Counts in a [`RecipeNode`] are per craft of the item above it. A part
//! that makes several per craft (`result_count`) is crafted only as often as
//! the parts above it need.

use std::collections::HashMap;

use serde::Serialize;

use crate::RecipeNode;

/// How far the player is with one part of a recipe tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeStatus {
    /// Enough of it is owned.
    Owned,
    /// Not enough is owned, but every direct part to build it is.
    Craftable,
    /// Some of it, or some of its parts, is owned.
    Partial,
    /// Nothing of it or its parts is owned.
    Missing,
}

/// What the player has of one direct part of a recipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PartStatus {
    /// Enough of the part itself.
    Part,
    /// Not enough of the part, but its blueprint.
    Blueprint,
    /// Neither.
    None,
}

/// How far the player is with a tracked item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackedStatus {
    /// The item is owned.
    Owned,
    /// Every direct part is in hand.
    Ready,
    /// Every part and resource it takes is covered.
    Covered,
    /// Neither.
    None,
}

/// One thing a recipe takes, with how much is owned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Need {
    pub unique_name: String,
    pub name: String,
    /// Needed for one craft of the item.
    pub needed: i64,
    pub owned: i64,
    /// What is still missing: `needed` minus `owned`, never below 0.
    pub short: i64,
}

/// The amount a recipe line asks for; a count of 0 still asks for one.
fn wanted(node: &RecipeNode) -> i64 {
    i64::from(node.count.max(1))
}

/// Parts a recipe lists twice (Akbolto: 2× Bolto) as one part with the
/// counts added, in the order they first appear, merged at every level.
pub(crate) fn merge(nodes: Vec<RecipeNode>) -> Vec<RecipeNode> {
    let mut out: Vec<RecipeNode> = Vec::with_capacity(nodes.len());
    for mut node in nodes {
        node.components = merge(node.components);
        match out.iter_mut().find(|n| n.unique_name == node.unique_name) {
            Some(existing) => existing.count += node.count,
            None => out.push(node),
        }
    }
    out
}

/// The status of a part in the recipe tree, from its own parts' status.
pub(crate) fn node_status(owned: i64, count: u32, components: &[RecipeNode]) -> NodeStatus {
    if owned >= i64::from(count) {
        NodeStatus::Owned
    } else if !components.is_empty() && components.iter().all(|c| c.status == NodeStatus::Owned) {
        NodeStatus::Craftable
    } else if owned > 0 || components.iter().any(|c| c.status != NodeStatus::Missing) {
        NodeStatus::Partial
    } else {
        NodeStatus::Missing
    }
}

/// Whether the player has a direct part, or else its blueprint: the first
/// part of the part's own recipe.
pub(crate) fn part_status(owned: i64, count: u32, components: &[RecipeNode]) -> PartStatus {
    if owned >= i64::from(count.max(1)) {
        PartStatus::Part
    } else if components.first().is_some_and(|b| b.owned > 0) {
        PartStatus::Blueprint
    } else {
        PartStatus::None
    }
}

/// The recipe has parts and every direct part is there.
pub(crate) fn has_all_parts(components: &[RecipeNode]) -> bool {
    !components.is_empty() && components.iter().all(|c| c.owned >= wanted(c))
}

/// Everything short across the whole tree, leaves and intermediates, sorted
/// by name.
pub(crate) fn shopping(components: &[RecipeNode]) -> Vec<Need> {
    fn walk(nodes: &[RecipeNode], crafts: i64, acc: &mut Vec<Need>) {
        for node in nodes {
            let needed = i64::from(node.count) * crafts;
            if !node.components.is_empty() {
                let own_crafts = div_ceil(needed, i64::from(node.result_count.max(1)));
                walk(&node.components, own_crafts, acc);
            }
            add(acc, node, needed);
        }
    }
    let mut acc = Vec::new();
    walk(components, 1, &mut acc);
    let mut needs = finish(acc);
    needs.retain(|n| n.short > 0);
    needs
}

/// What a tracked item still takes. An intermediate part the player owns
/// none of is broken down into its own recipe; anything else is counted as
/// it is. `item` itself is left out, as some recipes list the item they
/// build. Rows with the same name are merged, keeping the best owned count.
/// Sorted by name.
pub(crate) fn tracked(item: &str, components: &[RecipeNode]) -> Vec<Need> {
    fn walk(nodes: &[RecipeNode], crafts: i64, acc: &mut Vec<Need>) {
        for node in nodes {
            let needed = i64::from(node.count) * crafts;
            if node.components.is_empty() || node.owned > 0 {
                add(acc, node, needed);
            } else {
                let own_crafts = div_ceil(needed, i64::from(node.result_count.max(1)));
                walk(&node.components, own_crafts, acc);
            }
        }
    }
    let mut acc = Vec::new();
    walk(components, 1, &mut acc);
    acc.retain(|n| n.unique_name != item);

    let mut by_name: Vec<Need> = Vec::with_capacity(acc.len());
    for need in acc {
        match by_name.iter_mut().find(|n| n.name == need.name) {
            Some(existing) => {
                existing.needed += need.needed;
                existing.owned = existing.owned.max(need.owned);
            }
            None => by_name.push(need),
        }
    }
    finish(by_name)
}

/// The status of a tracked item that the player owns `owned` copies of.
pub(crate) fn tracked_status(
    owned: i64,
    components: &[RecipeNode],
    needs: &[Need],
) -> TrackedStatus {
    if owned > 0 {
        TrackedStatus::Owned
    } else if has_all_parts(components) {
        TrackedStatus::Ready
    } else if !needs.is_empty() && needs.iter().all(|n| n.short == 0) {
        TrackedStatus::Covered
    } else {
        TrackedStatus::None
    }
}

/// The most of each part that any of `recipes` needs for one craft, through
/// the whole tree (Aksomati Prime: 2× Barrel), by unique name.
pub fn required_counts<'a>(
    recipes: impl IntoIterator<Item = &'a [RecipeNode]>,
) -> HashMap<String, i64> {
    fn walk(nodes: &[RecipeNode], crafts: i64, out: &mut HashMap<String, i64>) {
        for node in nodes {
            let total = i64::from(node.count) * crafts;
            let entry = out.entry(node.unique_name.clone()).or_insert(0);
            *entry = (*entry).max(total);
            walk(&node.components, total, out);
        }
    }
    let mut out = HashMap::new();
    for recipe in recipes {
        walk(recipe, 1, &mut out);
    }
    out
}

fn add(acc: &mut Vec<Need>, node: &RecipeNode, needed: i64) {
    match acc.iter_mut().find(|n| n.unique_name == node.unique_name) {
        Some(existing) => existing.needed += needed,
        None => acc.push(Need {
            unique_name: node.unique_name.clone(),
            name: node.name.clone(),
            needed,
            owned: node.owned,
            short: 0,
        }),
    }
}

/// Fills in what is short and sorts by name, ignoring case.
fn finish(mut needs: Vec<Need>) -> Vec<Need> {
    for need in &mut needs {
        need.short = (need.needed - need.owned).max(0);
    }
    needs.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    });
    needs
}

fn div_ceil(a: i64, b: i64) -> i64 {
    (a + b - 1) / b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, count: u32, owned: i64, components: Vec<RecipeNode>) -> RecipeNode {
        let mut n = RecipeNode {
            unique_name: id.to_string(),
            name: id.to_string(),
            count,
            result_count: 1,
            owned,
            relics: Vec::new(),
            owned_relics: Vec::new(),
            status: NodeStatus::Missing,
            part: PartStatus::None,
            components,
        };
        n.status = node_status(n.owned, n.count, &n.components);
        n.part = part_status(n.owned, n.count, &n.components);
        n
    }

    #[test]
    fn merge_adds_counts_of_a_part_listed_twice() {
        let merged = merge(vec![
            node("Bolto", 1, 1, vec![]),
            node("Plastids", 50, 0, vec![]),
            node("Bolto", 1, 1, vec![]),
        ]);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].unique_name, "Bolto");
        assert_eq!(merged[0].count, 2);
    }

    #[test]
    fn has_all_parts_needs_every_direct_part() {
        assert!(!has_all_parts(&[]));
        assert!(has_all_parts(&[
            node("Barrel", 1, 1, vec![]),
            node("Ferrite", 0, 1, vec![])
        ]));
        assert!(!has_all_parts(&[node("Barrel", 2, 1, vec![])]));
    }

    #[test]
    fn node_status_follows_the_parts() {
        assert_eq!(node("A", 1, 1, vec![]).status, NodeStatus::Owned);
        assert_eq!(
            node("A", 1, 0, vec![node("B", 1, 1, vec![])]).status,
            NodeStatus::Craftable
        );
        assert_eq!(
            node(
                "A",
                1,
                0,
                vec![node("B", 1, 1, vec![]), node("C", 1, 0, vec![])]
            )
            .status,
            NodeStatus::Partial
        );
        assert_eq!(node("A", 2, 1, vec![]).status, NodeStatus::Partial);
        assert_eq!(
            node("A", 1, 0, vec![node("B", 1, 0, vec![])]).status,
            NodeStatus::Missing
        );
    }

    #[test]
    fn part_status_falls_back_to_the_blueprint() {
        assert_eq!(node("A", 1, 1, vec![]).part, PartStatus::Part);
        assert_eq!(
            node("A", 1, 0, vec![node("A BP", 1, 1, vec![])]).part,
            PartStatus::Blueprint
        );
        assert_eq!(
            node("A", 1, 0, vec![node("A BP", 1, 0, vec![])]).part,
            PartStatus::None
        );
    }

    #[test]
    fn shopping_lists_short_leaves_and_intermediates() {
        let mut barrel = node("Barrel", 2, 0, vec![node("Ferrite", 100, 150, vec![])]);
        barrel.result_count = 1;
        let needs = shopping(&[barrel, node("Blueprint", 1, 1, vec![])]);
        let names: Vec<_> = needs
            .iter()
            .map(|n| (n.name.as_str(), n.needed, n.short))
            .collect();
        assert_eq!(names, vec![("Barrel", 2, 2), ("Ferrite", 200, 50)]);
    }

    #[test]
    fn shopping_crafts_a_multi_result_part_only_as_often_as_needed() {
        let mut cell = node("Cell", 3, 0, vec![node("Salt", 10, 0, vec![])]);
        cell.result_count = 2;
        let needs = shopping(&[cell]);
        let salt = needs.iter().find(|n| n.name == "Salt").unwrap();
        assert_eq!(salt.needed, 20);
    }

    #[test]
    fn tracked_breaks_down_only_parts_owned_none_of() {
        let needs = tracked(
            "Item",
            &[
                node("Item", 1, 0, vec![]),
                node("Chassis", 1, 0, vec![node("Rubedo", 500, 600, vec![])]),
                node("Neuroptics", 1, 1, vec![node("Rubedo", 300, 600, vec![])]),
            ],
        );
        let rows: Vec<_> = needs
            .iter()
            .map(|n| (n.name.as_str(), n.needed, n.short))
            .collect();
        assert_eq!(rows, vec![("Neuroptics", 1, 0), ("Rubedo", 500, 0)]);
    }

    #[test]
    fn tracked_status_steps() {
        let parts = [node("A", 1, 1, vec![])];
        assert_eq!(tracked_status(1, &[], &[]), TrackedStatus::Owned);
        assert_eq!(tracked_status(0, &parts, &[]), TrackedStatus::Ready);
        let short = [node("A", 1, 0, vec![node("R", 5, 5, vec![])])];
        let needs = tracked("X", &short);
        assert_eq!(tracked_status(0, &short, &needs), TrackedStatus::Covered);
        assert_eq!(tracked_status(0, &short, &[]), TrackedStatus::None);
    }

    fn named(
        id: &str,
        name: &str,
        count: u32,
        owned: i64,
        components: Vec<RecipeNode>,
    ) -> RecipeNode {
        let mut n = node(id, count, owned, components);
        n.name = name.to_string();
        n
    }

    fn rows(needs: &[Need]) -> Vec<(&str, i64, i64, i64)> {
        needs
            .iter()
            .map(|n| (n.unique_name.as_str(), n.needed, n.owned, n.short))
            .collect()
    }

    #[test]
    fn tracked_merges_resources_across_the_tree() {
        let recipe = [
            named("/bp", "Braton Prime Blueprint", 1, 0, vec![]),
            named(
                "/barrel",
                "Barrel",
                1,
                0,
                vec![
                    named("/barrelBp", "Barrel Blueprint", 1, 0, vec![]),
                    named("/ferrite", "Ferrite", 100, 120, vec![]),
                ],
            ),
            named("/ferrite", "Ferrite", 50, 120, vec![]),
        ];
        assert_eq!(
            rows(&tracked("/braton", &recipe)),
            vec![
                ("/barrelBp", 1, 0, 1),
                ("/bp", 1, 0, 1),
                ("/ferrite", 150, 120, 30)
            ]
        );
    }

    #[test]
    fn tracked_merges_rows_with_the_same_name() {
        let recipe = [
            named("/braton", "Braton Prime", 1, 0, vec![]),
            named("/a/plat", "Plat", 2, 0, vec![]),
            named("/b/plat", "Plat", 3, 4, vec![]),
        ];
        assert_eq!(
            rows(&tracked("/braton", &recipe)),
            vec![("/a/plat", 5, 4, 1)]
        );
    }

    #[test]
    fn tree_statuses_after_merging() {
        let recipe = merge(vec![
            node("/bp", 1, 1, vec![]),
            node("/barrel", 1, 1, vec![]),
            node("/barrel", 1, 1, vec![]),
            node(
                "/stock",
                2,
                0,
                vec![
                    node("/stockbp", 1, 1, vec![]),
                    node("/ferrite", 100, 100, vec![]),
                ],
            ),
        ]);
        let statuses: Vec<_> = recipe
            .iter()
            .map(|n| node_status(n.owned, n.count, &n.components))
            .collect();
        assert_eq!(
            statuses,
            vec![
                NodeStatus::Owned,
                NodeStatus::Partial,
                NodeStatus::Craftable
            ]
        );
    }

    #[test]
    fn shopping_counts_result_counts_and_lists_intermediates() {
        let mut plate = node("/plate", 3, 0, vec![node("/alloy", 10, 5, vec![])]);
        plate.result_count = 2;
        assert_eq!(
            rows(&shopping(&[plate])),
            vec![("/alloy", 20, 5, 15), ("/plate", 3, 0, 3)]
        );
    }

    #[test]
    fn required_counts_take_the_most_any_recipe_needs() {
        let a = vec![node("Barrel", 2, 0, vec![node("Barrel BP", 1, 0, vec![])])];
        let b = vec![node("Barrel", 1, 0, vec![])];
        let counts = required_counts([a.as_slice(), b.as_slice()]);
        assert_eq!(counts["Barrel"], 2);
        assert_eq!(counts["Barrel BP"], 2);
    }
}
