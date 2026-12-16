import type { BountyRotation, ChallengeProgress, WorldState, WsBounty, WsBountyJob, WsChallenge } from "../../domain/worldstate.types";
import type { StoreStanding } from "../../domain/completionist";
import type { RewardGroup, CircuitTier, CircuitTrack, Reward, GiftAlerts, InvasionRewards } from "../../domain/rewards";
import type { Fixture } from "./scenario";

const inMinutes = (minutes: number) => new Date(Date.now() + minutes * 60_000).toISOString();

const fissure = (id: string, tier: string, tierNum: number, missionType: string, node: string, minutes: number, isHard = false) => ({
  id,
  expiry: inMinutes(minutes),
  node,
  missionType,
  enemy: "Corrupted",
  tier,
  tierNum,
  isStorm: false,
  isHard,
  active: true,
});

/** The weekly activities all end with the weekly reset. */
const WEEKLY_RESET = 3 * 24 * 60;
const DAILY_RESET = 300;

const bounty = (
  name: string,
  [minLevel, maxLevel]: [number, number],
  rotation: BountyRotation | null,
  pay: number[],
  extra: Partial<WsBountyJob> = {},
): WsBountyJob => ({
  id: name,
  name,
  task: null,
  mission: null,
  ally: null,
  minLevel,
  maxLevel,
  masteryReq: 0,
  pay,
  rotation,
  steelPath: false,
  narmer: false,
  vault: false,
  ...extra,
});

const bounties = (rotation: WsBounty["rotation"], jobs: WsBountyJob[], currency = "standing"): WsBounty => ({
  expiry: inMinutes(80),
  jobCount: jobs.length,
  currency,
  rotation,
  jobs,
});

const challenge = (kind: WsChallenge["kind"], name: string, task: string | null, standing: number | null, minutes: number): WsChallenge => ({
  id: `/Challenges/${name}`,
  kind,
  expiry: inMinutes(minutes),
  name,
  task,
  standing,
});

const archimedeaMission = (type: string, faction: string, deviation: string, risks: string[], elite: string[]) => ({
  type,
  faction,
  deviation: { name: deviation, description: `What ${deviation} does.` },
  risks: [...risks.map((name) => ({ name, description: null, elite: false })), ...elite.map((name) => ({ name, description: null, elite: true }))],
});

/** Every Timers section filled, so all branches of the screen render. */
export const worldstate: Fixture<WorldState> = {
  default: () => ({
    cetus: { expiry: inMinutes(42), isDay: true },
    vallis: { expiry: inMinutes(7), isWarm: false },
    cambion: { expiry: inMinutes(42), active: "fass" },
    zariman: { expiry: inMinutes(80), active: true, faction: "Corpus" },
    duviri: {
      mood: "Sorrow",
      next: "Fear",
      expiry: inMinutes(64),
      upcoming: ["Fear", "Joy", "Anger", "Envy"].map((mood, i) => ({ mood, start: inMinutes(64 + i * 120) })),
    },
    dailyReset: { expiry: inMinutes(DAILY_RESET) },
    weeklyReset: { expiry: inMinutes(WEEKLY_RESET) },
    bounties: {
      cetus: bounties("B", [
        bounty("Sabotage Bounty", [5, 15], "B", [400, 400, 400]),
        bounty("Capture Their Leader", [10, 30], "B", [590, 590, 590], { masteryReq: 1 }),
        bounty("Assassinate the Commander", [20, 40], "B", [650, 650, 650, 950], { masteryReq: 2 }),
        bounty("Find the Hidden Artifact", [100, 100], "B", [840, 840, 840, 840, 1660], { masteryReq: 10, steelPath: true }),
        bounty("Bring Them Home", [50, 70], "B", [770, 770, 770, 770, 1510], { narmer: true }),
      ]),
      vallis: bounties(null, [bounty("Archaeology", [20, 40], null, [650, 650, 650, 960], { masteryReq: 2 })]),
      cambion: bounties(
        "mixed",
        [
          bounty("Core Samples", [5, 15], "A", [4, 4, 4]),
          bounty("Arcana Isolation Vault", [30, 40], "C", [2, 2, 2, 4], { masteryReq: 5, vault: true }),
        ],
        "Mother Tokens",
      ),
      zariman: bounties(null, [
        bounty("Repel the Corpus", [90, 95], null, [], { task: "Kill 200 Enemies", mission: "Everview Arc (Zariman) · Void Flood" }),
        // Newer than the names HexDesk has.
        bounty("Zariman New Thing", [110, 115], null, [], { mission: "SolNode999" }),
      ]),
      // The bounty cycle is not known.
      "entrati-lab": bounties(null, []),
      hex: bounties(null, [
        bounty("From On High", [95, 100], null, [], {
          task: "Kill 35 enemies while above them",
          mission: "Solstice Square (Höllvania)",
          ally: "Arthur",
        }),
      ]),
    },
    sortie: {
      expiry: inMinutes(600),
      boss: "Vay Hek",
      faction: "Grineer",
      active: true,
      variants: [
        { missionType: "Exterminate", modifier: "Augmented Enemy Armor", node: "Cervantes (Earth)" },
        { missionType: "Spy", modifier: "Eximus Stronghold", node: "Everest (Earth)" },
        { missionType: "Assassination", modifier: "Energy Reduction", node: "Oro (Earth)" },
      ],
    },
    archonHunt: {
      expiry: inMinutes(WEEKLY_RESET),
      boss: "Archon Amar",
      faction: "Narmer",
      active: true,
      missions: [
        { type: "Exterminate", node: "Cervantes (Earth)" },
        { type: "Mobile Defense", node: "Tolstoj (Mercury)" },
        { type: "Assassination", node: "Oro (Earth)" },
      ],
    },
    circuit: { expiry: inMinutes(WEEKLY_RESET), normalFrames: ["Excalibur", "Trinity", "Ember"], hardWeapons: ["Braton", "Lato", "Skana"] },
    kahl: { expiry: inMinutes(WEEKLY_RESET) },
    deepArchimedea: {
      expiry: inMinutes(WEEKLY_RESET),
      missions: [
        archimedeaMission("Defense", "Murmur", "Eroding Senses", ["Fortified Foes"], ["Commanding Culverins"]),
        archimedeaMission("Alchemy", "Murmur", "Eximus Amphors", ["Devil's Bargain"], ["Entanglement"]),
        archimedeaMission("Disruption", "Murmur", "Sticky Fingers", [], []),
      ],
      modifiers: [
        { name: "Undersupplied", description: "Max ammo on all weapons reduced by 75%" },
        // Newer than the names HexDesk has.
        { name: "Anti Guard", description: null },
      ],
    },
    temporalArchimedea: {
      expiry: inMinutes(WEEKLY_RESET),
      missions: [archimedeaMission("Legacyte Harvest", "Techrot", "Growth Hormones", ["Balloonfest"], ["It's Alive"])],
      modifiers: [],
    },
    calendar: {
      expiry: inMinutes(WEEKLY_RESET),
      season: "Winter",
      days: [
        { day: 3, challenge: { name: "Starve the beast", description: "Destroy 75 Containers" }, upgrades: [], rewards: 0 },
        {
          day: 4,
          challenge: null,
          upgrades: [
            { name: "Heavy Mags", description: "Increase magazine capacity by 25%" },
            { name: "Power Gains", description: "Increase Ability Strength +25%." },
          ],
          rewards: 0,
        },
        { day: 13, challenge: null, upgrades: [], rewards: 2 },
      ],
    },
    descendia: {
      expiry: inMinutes(WEEKLY_RESET),
      floors: ["Excavation", "Mimics", "Pressure Gauge", "Boss"].map((type, index) => ({ floor: index + 1, type })),
    },
    arbitration: {
      expiry: inMinutes(25),
      current: { start: inMinutes(-35), node: "Tessera (Venus)", type: "Defense", faction: "Corpus" },
      upcoming: [
        { start: inMinutes(25), node: "Cinxia (Ceres)", type: "Interception", faction: "Grineer" },
        // Newer than the names HexDesk has.
        { start: inMinutes(85), node: "SolNode999", type: null, faction: null },
      ],
    },
    incursions: {
      expiry: inMinutes(DAILY_RESET),
      missions: [
        { node: "Everest (Earth)", type: "Excavation", faction: "Grineer" },
        // Newer than the names HexDesk has.
        { node: "SolNode999", type: null, faction: null },
      ],
    },
    voidTrader: {
      expiry: inMinutes(2000),
      activation: inMinutes(-500),
      character: "Baro Ki'Teer",
      location: "Larunda Relay (Mercury)",
      active: true,
      manifest: [
        { name: "Primed Continuity", uniqueName: "/Mods/PrimedContinuity", primePrice: 350, regularPrice: 110_000 },
        { name: "Prisma Gorgon", uniqueName: "/Weapons/PrismaGorgon", primePrice: 600, regularPrice: 175_000 },
        { name: "Void Trader Ki'Teer Syandana", primePrice: 400, regularPrice: 150_000 },
      ],
    },
    primeResurgence: {
      expiry: inMinutes(9000),
      activation: inMinutes(-100),
      active: true,
      manifest: [
        { name: "Mag Prime", uniqueName: "/Warframes/MagPrime", regalAyaPrice: 1 },
        { name: "Mag Prime Relic Pack", ayaPrice: 3 },
      ],
    },
    nightwave: {
      expiry: inMinutes(20_000),
      season: 12,
      active: true,
      challenges: [
        challenge("daily", "Artist", "Customize a piece of Equipment's colors.", 1000, DAILY_RESET),
        challenge("daily", "Energizing", "Pick up 20 Energy Orbs.", 1000, DAILY_RESET + 24 * 60),
        challenge("daily", "Researcher", "Scan 15 Objects or Enemies.", 1000, DAILY_RESET + 2 * 24 * 60),
        challenge("weekly", "Mission Complete XIX", "Complete 15 missions", 4500, WEEKLY_RESET),
        challenge("weekly", "Rifle Offense", "Kill 150 enemies with a Primary Rifle.", 4500, WEEKLY_RESET),
        challenge("elite", "Speedster", "Finish a Capture mission in less than 90 seconds", 7000, WEEKLY_RESET),
        // Newer than the names HexDesk has.
        challenge("elite", "Fast Capture", null, null, WEEKLY_RESET),
      ],
    },
    events: [
      {
        expiry: inMinutes(3000),
        label: "Thermia Fractures",
        description: "Seal fractures across the Orb Vallis",
        node: "Orb Vallis (Venus)",
        rewards: [{ name: "Opticor Vandal", count: 1 }],
      },
      { expiry: inMinutes(3000), label: "Operation: Belly of the Beast", description: null, node: null, rewards: [] },
    ],
    darvo: { expiry: inMinutes(300), item: "Hikou Prime", discount: 40, originalPrice: 80, salePrice: 48, amountTotal: 200, amountSold: 51 },
    news: [
      {
        message: "Prime Access: Mag Prime is here",
        link: "https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/1",
        date: "2026-11-10T16:00:00Z",
        stream: false,
        primeAccess: true,
        update: false,
      },
      {
        message: "Devstream 200 this Friday",
        link: "https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/1",
        date: "2026-11-08T16:00:00Z",
        stream: true,
        primeAccess: false,
        update: false,
      },
    ],
    alerts: [
      ...["Defense", "Sabotage"].map((missionType, index) => ({
        id: `gift${String(index + 1)}`,
        gift: true,
        expiry: inMinutes(WEEKLY_RESET),
        missionType,
        faction: "Grineer",
        node: "Cambria (Earth)",
        minLevel: 10,
        maxLevel: 15,
        rewards: [{ name: index === 0 ? "Caliban Systems" : "Caliban Blueprint", count: 1 }],
        rewardCredits: 10_000,
      })),
      {
        id: "a1",
        gift: false,
        expiry: inMinutes(45),
        missionType: "Survival",
        faction: "Corpus",
        node: "Kappa (Sedna)",
        minLevel: 20,
        maxLevel: 30,
        rewards: [{ name: "Orokin Catalyst Blueprint", count: 1 }],
        rewardCredits: 10_000,
      },
    ],
    invasions: [
      {
        id: "c1",
        planet: "Jupiter",
        name: "Infested Outbreak",
        attacker: "Infested",
        defender: "Corpus",
        share: 72.5,
        nodes: [
          {
            id: "i1",
            node: "Thebe (Jupiter)",
            name: "Infested Outbreak",
            share: 90,
          },
          {
            id: "i2",
            node: "Themisto (Jupiter)",
            name: "Phorid Manifestation",
            share: 55,
          },
        ],
      },
      {
        id: "c2",
        planet: "Pluto",
        name: "Grineer Offensive",
        attacker: "Grineer",
        defender: "Corpus",
        share: 48.6,
        nodes: [
          {
            id: "i3",
            node: "Cerberus (Pluto)",
            name: "Grineer Offensive",
            share: 48.6,
          },
        ],
      },
    ],
    construction: { fomorian: 57.4, razorback: 6.8 },
    fissures: [
      fissure("f1", "Lith", 1, "Capture", "Ukko (Void)", 23),
      fissure("f2", "Meso", 2, "Defense", "Stöfler (Lua)", 51),
      fissure("f3", "Axi", 4, "Survival", "Mot (Void)", 4),
      fissure("f4", "Requiem", 5, "Disruption", "Olympus (Mars)", 70),
      fissure("f5", "Omnia", 6, "Void Cascade", "Tuvul Commons (Zariman)", 48),
    ],
    spFissures: [fissure("sp1", "Neo", 3, "Extermination", "Gabii (Ceres)", 33, true)],
    voidStorms: [
      {
        id: "s1",
        expiry: inMinutes(33),
        node: "Korm's Belt (Earth Proxima)",
        missionType: "Skirmish",
        enemy: "Grineer",
        tier: "Lith",
        tierNum: 1,
        active: true,
      },
    ],
  }),
  empty: () => ({}),
};

const reward = (unique_name: string, name: string, category: string | null, count: number, chance: number | null, missing = false): Reward => ({
  unique_name,
  name,
  category,
  count,
  chance,
  missing,
});

/** Rewards for two bounties; the others have no known reward table. */
export const bountyRewards: Fixture<Record<string, RewardGroup[]>> = {
  default: () => {
    const oxium = reward("/Resources/Oxium", "Oxium", "Resources", 100, 0.2);
    const credits = reward("/_currency/Credits", "Credits", "Miscellaneous", 1500, 0.2);
    const chassis = reward("/Blueprints/GaraChassis", "Gara Chassis Blueprint", "Blueprints", 1, 0.0752, true);
    const unlisted = reward("/Blueprints/GarudaSystems", "Garuda Systems Blueprint", null, 1, 0.3056, true);
    return {
      "Sabotage Bounty": [
        { name: "Stage 1", rewards: [oxium, credits] },
        { name: "Stage 2", rewards: [{ ...oxium, chance: 0.1549 }, { ...credits, chance: 0.1549 }, chassis] },
        { name: "Stage 3 (final)", rewards: [{ ...chassis, chance: 0.3056 }, unlisted] },
      ],
      "Repel the Corpus": [
        { name: "Rewards", rewards: [reward("/_currency/Endo", "Endo", "Miscellaneous", 3000, 0.1136), { ...chassis, chance: 0.0974 }] },
      ],
      "Core Samples": [{ name: "Stage 1", rewards: [oxium] }],
    };
  },
  empty: () => ({}),
};

/** The player's standing in the current Nightwave season, read ten minutes ago. */
export const nightwaveStanding: Fixture<StoreStanding | null> = {
  default: () => ({ standing: 4500, rank: 12, rank_title: null, daily_left: null, read_at: Date.now() - 10 * 60_000 }),
  empty: () => null,
};

/** The player has done Energizing and is on the way with Rifle Offense. */
export const nightwaveProgress: Fixture<Record<string, ChallengeProgress>> = {
  default: () => ({
    "/Challenges/Energizing": { progress: 20, required: 20, done: true },
    "/Challenges/Rifle Offense": { progress: 116, required: 150, done: false },
  }),
  empty: () => ({}),
};

/** What the invasion nodes give; nobody can fight for the Infestation. */
export const invasionRewards: Fixture<Record<string, InvasionRewards>> = {
  default: () => ({
    i1: { attacker: [], defender: [reward("/Resources/Fieldron", "Fieldron", "Resources", 3, null)] },
    i2: { attacker: [], defender: [reward("/Resources/AladCoordinate", "Mutalist Alad V Nav Coordinate", "Resources", 1, null)] },
    i3: {
      attacker: [reward("/Parts/KarakWraithStock", "Karak Wraith Stock", "Parts", 1, null, true)],
      defender: [reward("/Resources/Fieldron", "Fieldron", "Resources", 3, null)],
    },
  }),
  empty: () => ({}),
};

/** Two alerts of Gift From The Lotus, both for Caliban. */
export const giftAlerts: Fixture<GiftAlerts> = {
  default: () => ({
    item: reward("/Warframes/Caliban", "Caliban", "Warframes", 1, null),
    rewards: {
      gift1: [reward("/Parts/CalibanSystems", "Caliban Systems", "Parts", 1, null, true)],
      gift2: [reward("/Blueprints/Caliban", "Caliban Blueprint", "Blueprints", 1, null)],
    },
  }),
  empty: () => ({ item: null, rewards: {} }),
};

/** Rewards of the activities with a reset, by their timer id. */
export const activityRewards: Fixture<Record<string, RewardGroup[]>> = {
  default: () => ({
    sortie: [
      {
        name: "Possible rewards",
        rewards: [
          reward("/_currency/Endo", "Endo", "Miscellaneous", 4000, 0.12),
          reward("/Blueprints/OrokinReactor", "Orokin Reactor Blueprint", "Blueprints", 1, 0.025),
          reward("/Mods/RifleRiven", "Rifle Riven Mod", "Mods", 1, 0.07),
        ],
      },
    ],
    "deep-archimedea": ["Silver rewards", "Gold rewards", "Legendary rewards"].map((name, index) => ({
      name,
      rewards: [reward("/Arcanes/MeleeDuplicate", "Melee Duplicate", "Arcanes", 1, 0.1 + index * 0.05, index === 0)],
    })),
    // As uneven as the real tables.
    descendia: [
      {
        name: "Roathe",
        rewards: ["Uriel Chassis Blueprint", "Uriel Neuroptics Blueprint", "Uriel Systems Blueprint", "Vinquibus Blueprint"].map((name, index) =>
          reward(`/Blueprints/${name}`, name, "Blueprints", 1, 0.125, index > 0),
        ),
      },
      {
        name: "Infernum 20",
        rewards: Array.from({ length: 27 }, (_, index) => reward(`/Arcanes/${String(index)}`, `Arcane ${String(index + 1)}`, "Arcanes", 3, 0.037)),
      },
      {
        name: "Infernum 20 (Steel Path)",
        rewards: Array.from({ length: 9 }, (_, index) =>
          reward(`/SteelArcanes/${String(index)}`, `Steel Arcane ${String(index + 1)}`, "Arcanes", 3, 0.1111),
        ),
      },
      { name: "Steel Essence (Steel Path)", rewards: [reward("/Resources/SteelEssence", "Steel Essence", "Resources", 25, 1)] },
    ],
    "calendar-1999": [
      {
        name: "Day 13",
        rewards: [
          reward("/Shards/Crimson", "Crimson Archon Shard", "Resources", 1, null),
          reward("/Packs/Arcanes", "Arcane Enhancements", null, 1, null),
        ],
      },
    ],
    "archon-hunt": [
      {
        name: "One Archon Shard",
        rewards: [
          reward("/Shards/Crimson", "Crimson Archon Shard", "Resources", 1, null),
          reward("/Shards/TauCrimson", "Tauforged Crimson Archon Shard", "Resources", 1, null),
        ],
      },
      { name: "Possible rewards", rewards: [reward("/Resources/Kuva", "Kuva", "Resources", 12_000, 0.12)] },
    ],
  }),
  empty: () => ({}),
};

const tier = (number: number, label: string, progress: number, rewards: Reward[], repeats = false): CircuitTier => ({
  tier: number,
  label,
  progress,
  repeats,
  reached: false,
  own: false,
  rewards,
});

/** A tier with what the player gets there. */
const ownTier = (number: number, progress: number, reached: boolean, own: Reward): CircuitTier => ({
  ...tier(number, "", progress, [own]),
  reached,
  own: true,
});

/** A few tiers of both tracks, as the backend lists them (`hexdesk-data`). The player made a choice for the Steel Path only. */
export const circuit: Fixture<CircuitTrack[]> = {
  default: () => [
    {
      id: "normal",
      choices: [
        reward("/Warframes/Excalibur", "Excalibur", "Warframes", 1, null),
        reward("/Warframes/Trinity", "Trinity", "Warframes", 1, null, true),
        reward("/Warframes/Ember", "Ember", "Warframes", 1, null),
      ],
      chosen: [],
      progress: null,
      tiers: [
        tier(1, "Random reward", 190, [
          reward("/Arcanes/Ice", "Arcane Ice", "Arcanes", 1, 0.0067, true),
          reward("/_currency/Endo", "Endo", "Miscellaneous", 250, 0.0067),
        ]),
        tier(2, "Neuroptics Blueprint", 400, [
          reward("/Blueprints/ExcaliburNeuroptics", "Excalibur Neuroptics Blueprint", "Blueprints", 1, null),
          reward("/Blueprints/TrinityNeuroptics", "Trinity Neuroptics Blueprint", "Blueprints", 1, null, true),
        ]),
        tier(7, "Augment mod", 1950, []),
        tier(11, "Credits or Endo", 900, [reward("/_currency/Credits", "Credits", "Miscellaneous", 1500, 0.5)], true),
      ],
    },
    {
      id: "steel-path",
      choices: [
        reward("/Adapters/Braton", "Braton Incarnon Genesis", "Resources", 1, null),
        reward("/Adapters/Lato", "Lato Incarnon Genesis", "Resources", 1, null),
      ],
      chosen: ["/Adapters/Braton"],
      progress: { earned: 1200, next_tier: 4, next_at: 1335 },
      tiers: [
        ownTier(1, 285, true, reward("/Resources/Forma", "Forma", "Resources", 3, null)),
        ownTier(2, 600, true, reward("/Arcanes/Intention", "Arcane Intention", "Arcanes", 1, null, true)),
        ownTier(4, 1335, false, reward("/_currency/Endo", "Endo", "Miscellaneous", 400, null)),
        ownTier(5, 1785, false, reward("/Adapters/Braton", "Braton Incarnon Genesis", "Resources", 1, null)),
        tier(11, "Random reward", 1400, [reward("/_currency/Credits", "Credits", "Miscellaneous", 10_000, 0.5)], true),
      ],
    },
  ],
  empty: () => [],
};
