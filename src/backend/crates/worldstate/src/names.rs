//! The names the worldstate refers to by path or id.

use std::collections::HashMap;

use serde_json::Value;

use crate::parse::path_display_name;

/// One solar node.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Node {
    /// "Hepit (Void)".
    pub name: String,
    /// The faction that holds it.
    pub enemy: String,
    pub mission_type: String,
}

/// English text by language path and the solar nodes by id. Empty names
/// still parse a worldstate: paths and ids then show in a readable form.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Names {
    languages: HashMap<String, String>,
    /// The explanation of a language entry, such as what a risk of an
    /// Archimedea does, by the same key as `languages`.
    descriptions: HashMap<String, String>,
    nodes: HashMap<String, Node>,
    /// Nodes the node file lacks, named from another source. Kept apart so
    /// they never make a missing node file look complete.
    filled: HashMap<String, Node>,
}

impl Names {
    /// The names of a WFCD `languages.json` and `solNodes.json`.
    pub fn new(languages: &Value, sol_nodes: &Value) -> Names {
        Names {
            languages: parse_languages(languages, "value"),
            descriptions: parse_languages(languages, "desc"),
            nodes: parse_nodes(sol_nodes),
            filled: HashMap::new(),
        }
    }

    /// True when either file gave nothing, so names are missing.
    pub fn is_incomplete(&self) -> bool {
        self.languages.is_empty() || self.nodes.is_empty()
    }

    /// The English text of a `/Lotus/Language/...` path, or the path's last
    /// part spelled out when it is unknown.
    pub fn text(&self, path: &str) -> String {
        match self.known_text(path) {
            Some(text) => text.to_string(),
            None => path_display_name(path),
        }
    }

    /// The English text of a `/Lotus/Language/...` path, when it is known.
    pub fn known_text(&self, path: &str) -> Option<&str> {
        self.languages.get(&path.to_lowercase()).map(String::as_str)
    }

    /// The explanation of a language entry, when it has one.
    pub fn description(&self, key: &str) -> Option<&str> {
        self.descriptions
            .get(&key.to_lowercase())
            .map(String::as_str)
    }

    /// Adds the nodes `names` names that the node file lacks, such as the
    /// nodes of a new update before the file has them. Their faction and
    /// mission type stay unknown; a node the file has keeps its own name.
    pub fn fill_missing_nodes<'a>(&mut self, names: impl IntoIterator<Item = (&'a str, &'a str)>) {
        for (id, name) in names {
            if !self.nodes.contains_key(id) {
                self.filled.insert(
                    id.to_string(),
                    Node {
                        name: name.to_string(),
                        ..Node::default()
                    },
                );
            }
        }
    }

    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.get(id).or_else(|| self.filled.get(id))
    }

    /// The name of a node. Relays and Railjack nodes that the file lacks are
    /// named from their id.
    pub fn node_name(&self, id: &str) -> String {
        if let Some(node) = self.node(id) {
            return node.name.clone();
        }
        if let Some(stripped) = id.strip_suffix("HUB") {
            return format!("{stripped} Relay");
        }
        if let Some(stripped) = id.strip_prefix("CrewBattleNode") {
            return format!("Railjack {stripped}");
        }
        id.to_string()
    }

    pub fn node_enemy(&self, id: &str) -> String {
        self.node(id).map(|n| n.enemy.clone()).unwrap_or_default()
    }

    pub fn node_mission_type(&self, id: &str) -> String {
        self.node(id)
            .map(|n| n.mission_type.clone())
            .unwrap_or_default()
    }
}

/// The path to English text map of WFCD `languages.json`, from the field
/// `field` of each entry. Its paths are kept in lower case: the file writes
/// most of them that way, the worldstate does not.
fn parse_languages(v: &Value, field: &str) -> HashMap<String, String> {
    v.as_object()
        .map(|obj| {
            obj.iter()
                .filter_map(|(k, val)| {
                    let text = val.get(field)?.as_str()?;
                    Some((k.to_lowercase(), text.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The node id to node map of WFCD `solNodes.json`.
fn parse_nodes(v: &Value) -> HashMap<String, Node> {
    let text = |val: &Value, key: &str| {
        val.get(key)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    v.as_object()
        .map(|obj| {
            obj.iter()
                .filter_map(|(k, val)| {
                    let name = val.get("value")?.as_str()?.to_string();
                    Some((
                        k.clone(),
                        Node {
                            name,
                            enemy: text(val, "enemy"),
                            mission_type: text(val, "type"),
                        },
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}
