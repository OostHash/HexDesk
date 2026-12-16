//! The bounty cycle of browse.wf: the bounties of the Zariman, Cavia and the
//! Hex, which the worldstate of the game does not list.
//!
//! It only adds details. The reset times stay those of the worldstate, and a
//! cycle is used no longer than until its own expiry.

use serde::Deserialize;

use crate::check::AnswerError;

/// A cycle lasts 150 minutes. An expiry further ahead than this is not one.
const MAX_AHEAD_MS: i64 = 3 * 60 * 60 * 1000;
/// More bounties at one location than this is not a bounty board.
const MAX_BOUNTIES: usize = 20;
const MAX_PATH: usize = 256;

/// The bounties of one cycle, by location.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BountyCycle {
    #[serde(rename = "expiry")]
    expiry_ms: i64,
    /// The faction on the Zariman, such as `FC_CORPUS`.
    #[serde(rename = "zarimanFaction", default)]
    faction: Option<String>,
    bounties: Boards,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Boards {
    #[serde(rename = "ZarimanSyndicate")]
    zariman: Vec<CycleBounty>,
    #[serde(rename = "EntratiLabSyndicate")]
    cavia: Vec<CycleBounty>,
    #[serde(rename = "HexSyndicate")]
    hex: Vec<CycleBounty>,
}

/// One bounty, by the internal names of its parts.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub(crate) struct CycleBounty {
    /// A solar node id.
    pub(crate) node: String,
    /// The path of a challenge.
    pub(crate) challenge: String,
    /// The path of the Hex member who comes along.
    #[serde(default)]
    pub(crate) ally: Option<String>,
}

fn is_lotus_path(text: &str) -> bool {
    text.len() <= MAX_PATH
        && text.starts_with("/Lotus/")
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/_-".contains(&b))
}

impl CycleBounty {
    fn is_valid(&self) -> bool {
        let is_node = (1..=64).contains(&self.node.len())
            && self.node.bytes().all(|b| b.is_ascii_alphanumeric());
        is_node && is_lotus_path(&self.challenge) && self.ally.as_deref().is_none_or(is_lotus_path)
    }

    /// "Amir" for `.../AmirAllyAgent`.
    pub(crate) fn ally_name(&self) -> Option<&str> {
        let name = self
            .ally
            .as_deref()?
            .rsplit('/')
            .next()?
            .strip_suffix("AllyAgent")?;
        (!name.is_empty()).then_some(name)
    }
}

impl BountyCycle {
    /// The cycle an answer holds. Refused when it is not complete, names
    /// anything that is not a node or path, or does not run at `now_ms`: the
    /// source can answer with the previous cycle just after a change.
    pub fn from_answer(answer: &[u8], now_ms: i64) -> Result<BountyCycle, AnswerError> {
        let cycle: BountyCycle = serde_json::from_slice(answer)
            .map_err(|error| AnswerError::Syntax(error.to_string()))?;
        for board in [
            &cycle.bounties.zariman,
            &cycle.bounties.cavia,
            &cycle.bounties.hex,
        ] {
            if !(1..=MAX_BOUNTIES).contains(&board.len())
                || !board.iter().all(CycleBounty::is_valid)
            {
                return Err(AnswerError::Shape("a bounty cycle with its bounties"));
            }
        }
        if !cycle.is_current(now_ms) {
            return Err(AnswerError::Shape("the current bounty cycle"));
        }
        Ok(cycle)
    }

    /// Whether the cycle runs at `now_ms`.
    pub fn is_current(&self, now_ms: i64) -> bool {
        (now_ms + 1..=now_ms + MAX_AHEAD_MS).contains(&self.expiry_ms)
    }

    pub(crate) fn zariman_faction(&self) -> Option<&str> {
        self.faction.as_deref()
    }

    /// The bounties of a location, by its key in the parsed worldstate.
    pub(crate) fn board(&self, location: &str) -> &[CycleBounty] {
        match location {
            "zariman" => &self.bounties.zariman,
            "entrati-lab" => &self.bounties.cavia,
            "hex" => &self.bounties.hex,
            _ => &[],
        }
    }
}

/// What the place of a bounty on its board says about it. The cycle lists the
/// bounties from the lowest to the highest level, as the game and browse.wf
/// do, and names neither the levels nor the rewards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tier {
    pub(crate) min_level: i64,
    pub(crate) max_level: i64,
    /// The path of its reward table.
    pub(crate) table: &'static str,
}

const fn tier(min_level: i64, max_level: i64, table: &'static str) -> Tier {
    Tier {
        min_level,
        max_level,
        table,
    }
}

macro_rules! deck {
    ($table:literal) => {
        concat!("/Lotus/Types/Game/MissionDecks/", $table)
    };
}

const ZARIMAN_TIERS: [Tier; 5] = [
    tier(50, 55, deck!("ZarimanJobMissionRewards/TierATableRewards")),
    tier(60, 65, deck!("ZarimanJobMissionRewards/TierBTableRewards")),
    tier(70, 75, deck!("ZarimanJobMissionRewards/TierCTableARewards")),
    tier(90, 95, deck!("ZarimanJobMissionRewards/TierDTableRewards")),
    tier(
        110,
        115,
        deck!("ZarimanJobMissionRewards/TierETableRewards"),
    ),
];
const CAVIA_TIERS: [Tier; 5] = [
    tier(
        55,
        60,
        deck!("EntratiLabJobMissionReward/TierATableRewards"),
    ),
    tier(
        65,
        70,
        deck!("EntratiLabJobMissionReward/TierBTableRewards"),
    ),
    tier(
        75,
        80,
        deck!("EntratiLabJobMissionReward/TierCTableRewards"),
    ),
    tier(
        95,
        100,
        deck!("EntratiLabJobMissionReward/TierDTableRewards"),
    ),
    tier(
        115,
        120,
        deck!("EntratiLabJobMissionReward/TierETableRewards"),
    ),
];
const HEX_TIERS: [Tier; 7] = [
    tier(65, 70, deck!("1999MissionRewards/TierABountyRewards")),
    tier(75, 80, deck!("1999MissionRewards/TierBBountyRewards")),
    tier(85, 90, deck!("1999MissionRewards/TierCBountyRewards")),
    tier(95, 100, deck!("1999MissionRewards/TierDBountyRewards")),
    tier(105, 110, deck!("1999MissionRewards/TierEBountyRewards")),
    tier(115, 120, deck!("1999MissionRewards/TierFBountyRewards")),
    tier(
        125,
        130,
        deck!("1999MissionRewards/InfestedLichBountyRewards"),
    ),
];

/// The tier of the bounty at `index` of a location with `count` bounties.
/// `None` when the board has another size than the tiers are known for.
pub(crate) fn tier_of(location: &str, index: usize, count: usize) -> Option<Tier> {
    let tiers: &[Tier] = match location {
        "zariman" => &ZARIMAN_TIERS,
        "entrati-lab" => &CAVIA_TIERS,
        "hex" => &HEX_TIERS,
        _ => return None,
    };
    (tiers.len() == count)
        .then(|| tiers.get(index).copied())
        .flatten()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::{json, Value};

    pub(crate) const NOW: i64 = 1_797_280_000_000;

    /// An answer whose cycle ends an hour after [`NOW`].
    pub(crate) fn answer() -> Value {
        let bounty = |node: &str, challenge: &str| json!({ "node": node, "challenge": format!("/Lotus/Types/Challenges/{challenge}") });
        let board = |node: &str, challenge: &str, count: usize| {
            Value::from(vec![bounty(node, challenge); count])
        };
        let mut hex = board("SolNode851", "Vania/VaniaDestroyPropsEasy", 7);
        hex[0]["ally"] = json!("/Lotus/Types/Gameplay/1999Wf/ProtoframeAllies/AmirAllyAgent");
        json!({
            "expiry": NOW + 3_600_000,
            "rot": "A",
            "vaultRot": "B",
            "zarimanFaction": "FC_CORPUS",
            "bounties": {
                "ZarimanSyndicate": board("SolNode230", "Zariman/ZarimanKillCorpusHardChallenge", 5),
                "EntratiLabSyndicate": board("SolNode718", "EntratiLab/EntratiLabSummonNecramechChallenge", 5),
                "HexSyndicate": hex,
            },
        })
    }

    fn read(answer: &Value) -> Result<BountyCycle, AnswerError> {
        BountyCycle::from_answer(answer.to_string().as_bytes(), NOW)
    }

    #[test]
    fn a_complete_current_cycle_is_accepted() {
        let cycle = read(&answer()).expect("the answer is complete");
        assert_eq!(cycle.board("zariman").len(), 5);
        assert_eq!(cycle.board("hex")[0].ally_name(), Some("Amir"));
        assert_eq!(cycle.board("hex")[1].ally_name(), None);
        assert!(cycle.board("cetus").is_empty());
        assert_eq!(cycle.zariman_faction(), Some("FC_CORPUS"));
    }

    #[test]
    fn a_cycle_that_does_not_run_now_is_refused() {
        for expiry in [0, NOW - 1, NOW, NOW + MAX_AHEAD_MS + 1, i64::MAX] {
            let mut answer = answer();
            answer["expiry"] = json!(expiry);
            assert!(
                matches!(read(&answer), Err(AnswerError::Shape(_))),
                "{expiry}"
            );
        }
        let cycle = read(&answer()).expect("the answer is complete");
        assert!(cycle.is_current(NOW + 3_599_999));
        assert!(!cycle.is_current(NOW + 3_600_000));
    }

    #[test]
    fn an_incomplete_or_malformed_answer_is_refused() {
        let changed = |change: &dyn Fn(&mut Value)| {
            let mut answer = answer();
            change(&mut answer);
            read(&answer)
        };
        let board = |a: &mut Value, value: Value| a["bounties"]["ZarimanSyndicate"] = value;
        let first = |a: &mut Value, field: &str, value: Value| {
            a["bounties"]["ZarimanSyndicate"][0][field] = value;
        };
        assert!(changed(&|_| ()).is_ok());
        assert!(changed(&|a| board(a, json!([]))).is_err());
        assert!(changed(&|a| board(a, Value::Null)).is_err());
        assert!(changed(&|a| {
            let one = a["bounties"]["ZarimanSyndicate"][0].clone();
            board(a, Value::from(vec![one; MAX_BOUNTIES + 1]));
        })
        .is_err());
        for node in [json!(""), json!("Sol Node"), json!("<b>"), json!(5)] {
            assert!(
                changed(&|a| first(a, "node", node.clone())).is_err(),
                "{node}"
            );
        }
        for path in [
            json!("ZarimanKill"),
            json!("https://example.org"),
            json!("/Lotus/<script>"),
            json!(format!("/Lotus/{}", "a".repeat(MAX_PATH))),
        ] {
            assert!(
                changed(&|a| first(a, "challenge", path.clone())).is_err(),
                "{path}"
            );
            assert!(
                changed(&|a| first(a, "ally", path.clone())).is_err(),
                "{path}"
            );
        }
        assert!(BountyCycle::from_answer(b"<html>502</html>", NOW).is_err());
        assert!(BountyCycle::from_answer(b"[]", NOW).is_err());
    }

    #[test]
    fn a_tier_is_known_only_for_a_board_of_the_expected_size() {
        let levels = |location: &str, index: usize, count: usize| {
            tier_of(location, index, count).map(|t| (t.min_level, t.max_level))
        };
        assert_eq!(levels("zariman", 0, 5), Some((50, 55)));
        assert_eq!(levels("entrati-lab", 4, 5), Some((115, 120)));
        assert_eq!(levels("hex", 6, 7), Some((125, 130)));
        assert_eq!(levels("hex", 0, 6), None);
        assert_eq!(levels("cetus", 0, 5), None);
        assert_eq!(
            tier_of("hex", 6, 7).map(|t| t.table),
            Some("/Lotus/Types/Game/MissionDecks/1999MissionRewards/InfestedLichBountyRewards")
        );
    }
}
