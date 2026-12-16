// Kept in the frontend domain so the UI does not depend on backend internals.
export type FissureVariant = "normal" | "hard" | "storm";

export interface WsCycle {
  expiry: string;
}
export interface WsCetus extends WsCycle {
  isDay: boolean;
}
export interface WsVallis extends WsCycle {
  isWarm: boolean;
}
export interface WsCambion extends WsCycle {
  active: "fass" | "vome";
}
export interface WsZariman extends WsCycle {
  active: boolean;
  /** The faction of the cycle; null when the bounty cycle is not known. */
  faction: string | null;
}

export interface WsSortieVariant {
  missionType: string;
  modifier: string;
  node: string;
}
export interface WsSortie {
  expiry: string;
  boss: string;
  faction: string;
  variants: WsSortieVariant[];
  active: boolean;
}
export interface WsMission {
  type: string;
  node: string;
}
export interface WsArchon {
  expiry: string;
  boss: string;
  faction: string;
  missions: WsMission[];
  active: boolean;
}
export interface WsManifestItem {
  name: string;
  uniqueName?: string;
  primePrice?: number;
  regularPrice?: number;
  ayaPrice?: number;
  regalAyaPrice?: number;
}
export interface WsTrader {
  expiry: string;
  activation: string;
  character: string;
  location: string;
  active: boolean;
  manifest: WsManifestItem[];
}
export interface WsPrimeResurgence {
  expiry: string;
  activation: string;
  active: boolean;
  manifest: WsManifestItem[];
}
export interface WsChallenge {
  id: string;
  /** "elite" is a weekly challenge that gives more standing. */
  kind: "daily" | "weekly" | "elite";
  expiry: string;
  name: string;
  /** Null when the challenge is newer than the names HexDesk has. */
  task: string | null;
  standing: number | null;
}
/** How far the player is in a Nightwave challenge (get_nightwave_progress). */
export interface ChallengeProgress {
  progress: number;
  /** How often the task has to be done; null when the export does not say. */
  required: number | null;
  done: boolean;
}
/** A deviation, risk or personal modifier of an Archimedea. */
export interface WsCondition {
  name: string;
  /** What it does; null when it is not known. */
  description: string | null;
}
export interface WsArchimedea {
  expiry: string;
  missions: {
    type: string;
    faction: string;
    deviation: WsCondition | null;
    /** `elite` marks a risk only the elite version has. */
    risks: (WsCondition & { elite: boolean })[];
  }[];
  modifiers: WsCondition[];
}
/** The 1999 calendar of this week. */
export interface WsCalendar {
  expiry: string;
  /** "Winter". */
  season: string;
  /** The days that hold something. The rewards to choose from are in get_activity_rewards, as "Day 13". */
  days: { day: number; challenge: WsCondition | null; upgrades: WsCondition[]; rewards: number }[];
}
/** One arbitration. Type and faction are null for a node the names lack. */
export interface WsArbitrationMission {
  start: string;
  node: string;
  type: string | null;
  faction: string | null;
}
/** The arbitration of this hour and the next few, by the schedule of browse.wf. */
export interface WsArbitration {
  expiry: string;
  current: WsArbitrationMission;
  upcoming: WsArbitrationMission[];
}
/** The Steel Path Incursions of today. Type and faction are null for a node the names lack. */
export interface WsIncursions {
  expiry: string;
  missions: { node: string; type: string | null; faction: string | null }[];
}
/** The Descendia of this week: the mission type of each floor. */
export interface WsDescendia {
  expiry: string;
  floors: { floor: number; type: string }[];
}
export interface WsNight {
  expiry: string;
  season: number;
  active: boolean;
  challenges: WsChallenge[];
}
export interface WsFissure {
  id: string;
  expiry: string;
  node: string;
  missionType: string;
  enemy: string;
  tier: string;
  tierNum: number;
  isStorm: boolean;
  isHard: boolean;
  active: boolean;
}
export interface WsStorm {
  id: string;
  expiry: string;
  node: string;
  missionType: string;
  enemy: string;
  tier: string;
  tierNum: number;
  active: boolean;
}
export type MatchedFissure = { f: WsFissure | WsStorm; variant: FissureVariant };
export type SeenFissures = Map<string, Set<string>>;
export interface WsReward {
  name: string;
  count: number;
}
export interface WsAlert {
  id: string;
  /** Whether it belongs to Gift From The Lotus. */
  gift: boolean;
  expiry: string;
  missionType: string;
  faction: string;
  node: string;
  /** The enemy levels; null when the worldstate does not give them. */
  minLevel: number | null;
  maxLevel: number | null;
  rewards: WsReward[];
  rewardCredits: number;
}
/** One node of an invasion. */
export interface WsInvasionNode {
  id: string;
  node: string;
  /** "Corpus Siege"; can differ from that of the whole invasion. */
  name: string;
  /** The part of the attacker, 0 to 100. */
  share: number;
}
/** How far the Balor Fomorian and the Razorback Armada are built, 0 to 100. */
export interface WsConstruction {
  fomorian: number;
  razorback: number;
}
/** The invasion of a planet: its nodes are one fight. Their rewards come from get_invasion_rewards. */
export interface WsInvasion {
  id: string;
  planet: string;
  name: string;
  attacker: string;
  defender: string;
  /** The part of the attacker over all nodes, 0 to 100. */
  share: number;
  nodes: WsInvasionNode[];
}
export interface WsDarvo {
  expiry: string;
  item: string;
  discount: number;
  originalPrice: number;
  salePrice: number;
  amountTotal: number;
  amountSold: number;
}
export interface WsCircuit {
  expiry: string;
  normalFrames: string[];
  hardWeapons: string[];
}
export interface WsSimple {
  expiry: string;
}
/** The Duviri Spiral's mood, when it ends and the mood after it. */
export interface WsDuviri {
  mood: string;
  next: string;
  expiry: string;
  /** The moods after this one, until it comes back. */
  upcoming: { mood: string; start: string }[];
}
export type BountyRotation = "A" | "B" | "C";
/** One bounty. */
export interface WsBountyJob {
  id: string;
  name: string;
  /** What it asks for; null for the open worlds, where the worldstate does not say it. */
  task: string | null;
  /** "Everview Arc (Zariman) · Void Flood", for a bounty in a mission. */
  mission: string | null;
  /** The Hex member who comes along. */
  ally: string | null;
  minLevel: number | null;
  maxLevel: number | null;
  masteryReq: number | null;
  /** What each stage pays, in the currency of the location. */
  pay: number[];
  /** Null when the reward table does not name it. */
  rotation: BountyRotation | null;
  steelPath: boolean;
  narmer: boolean;
  /** An Arcana Isolation Vault of Cambion Drift. */
  vault: boolean;
}
/** The bounties of a location. Zariman, Cavia and Hex have no jobs while their bounty cycle is not known. */
export interface WsBounty {
  expiry: string;
  jobCount: number;
  /** "standing" or "Mother Tokens". */
  currency: string;
  /** "mixed" when the bounties differ; null when it is not known. */
  rotation: BountyRotation | "mixed" | null;
  jobs: WsBountyJob[];
}
export interface WsEvent {
  expiry: string;
  label: string;
  /** Null when the text or the node is not known. */
  description: string | null;
  node: string | null;
  rewards: WsReward[];
}
export interface WsNews {
  message: string;
  link: string;
  date: string | number;
  stream: boolean;
  primeAccess: boolean;
  update: boolean;
}

export interface WorldState {
  cetus?: WsCetus;
  vallis?: WsVallis;
  cambion?: WsCambion;
  zariman?: WsZariman;
  duviri?: WsDuviri;
  /** Next 00:00 UTC. */
  dailyReset?: WsSimple;
  /** Next Monday 00:00 UTC. */
  weeklyReset?: WsSimple;
  bounties?: Record<string, WsBounty>;
  sortie?: WsSortie;
  archonHunt?: WsArchon;
  voidTrader?: WsTrader;
  nightwave?: WsNight;
  primeResurgence?: WsPrimeResurgence;
  circuit?: WsCircuit;
  kahl?: WsSimple;
  deepArchimedea?: WsArchimedea;
  temporalArchimedea?: WsArchimedea;
  calendar?: WsCalendar;
  descendia?: WsDescendia;
  incursions?: WsIncursions;
  arbitration?: WsArbitration;
  events?: WsEvent[];
  news?: WsNews[];
  darvo?: WsDarvo;
  alerts?: WsAlert[];
  invasions?: WsInvasion[];
  construction?: WsConstruction;
  fissures?: WsFissure[];
  spFissures?: WsFissure[];
  voidStorms?: WsStorm[];
}
