import { ChevronDown, Swords } from "lucide-react";
import { useId } from "react";
import { useInvasionRewards } from "../../api/worldstate";
import { countMissing, missingLabel, type InvasionRewards } from "../../domain/rewards";
import type { WsConstruction, WsInvasion, WsInvasionNode } from "../../domain/worldstate.types";
import { TileGrid } from "../../patterns/TileGrid";
import { cn } from "../../primitives/cn";
import { Badge, Card, EmptyState, Icon, ProgressBar } from "../../primitives/display";
import { DetailsCard } from "./components/DetailsCard";
import { RewardName } from "./components/RewardList";
import type { Disclosure, TimersTabProps } from "./tabs.types";

/** "54.3%", always with one decimal. */
const shareText = (share: number) => `${share.toFixed(1)}%`;

/** How a fight stands: a bar with the attacker's part, and both sides with theirs. */
function Share({ name, attacker, defender, share }: { name: string; attacker: string; defender: string; share: number }) {
  return (
    <div className="flex flex-col gap-1">
      <progress
        value={share}
        max={100}
        aria-label={`${attacker} share of ${name}`}
        className="h-1.5 w-full appearance-none overflow-hidden rounded-full [&::-webkit-progress-bar]:bg-hover [&::-webkit-progress-value]:bg-accent"
      />
      <div className="flex justify-between gap-2 text-xs tabular-nums">
        <span>
          {attacker} {shareText(share)}
        </span>
        <span>
          {shareText(100 - share)} {defender}
        </span>
      </div>
    </div>
  );
}

function Node({ node, invasion, rewards }: { node: WsInvasionNode; invasion: WsInvasion; rewards: InvasionRewards | undefined }) {
  const { attacker, defender } = invasion;
  return (
    <li className="flex flex-col gap-1 border-b border-border/60 py-2 last:border-b-0">
      <span className="flex items-center gap-2 text-sm">
        <span className="min-w-0 truncate font-semibold">{node.node}</span>
        {node.name !== invasion.name && <Badge tone="warning">{node.name}</Badge>}
      </span>
      <Share name={node.node} attacker={attacker} defender={defender} share={node.share} />
      <dl className="grid grid-cols-[auto_1fr] gap-x-3 text-xs">
        {(
          [
            [attacker, rewards?.attacker ?? []],
            [defender, rewards?.defender ?? []],
          ] as const
        ).map(
          ([side, given]) =>
            given.length > 0 && (
              <div key={side} className="contents">
                <dt className="text-muted">{side}</dt>
                <dd className="flex flex-col">
                  {given.map((reward) => (
                    <span key={reward.unique_name} className="flex flex-wrap items-center gap-2">
                      <RewardName reward={reward} />
                    </span>
                  ))}
                </dd>
              </div>
            ),
        )}
      </dl>
    </li>
  );
}

function InvasionCard({ invasion, expanded, onExpandedChange }: { invasion: WsInvasion } & ReturnType<Disclosure>) {
  const bodyId = useId();
  const rewards = useInvasionRewards();
  const { planet, name, attacker, defender, share, nodes } = invasion;
  const missing = countMissing(nodes.map(({ id }) => [{ name: id, rewards: [...(rewards[id]?.attacker ?? []), ...(rewards[id]?.defender ?? [])] }]));
  return (
    <li>
      <Card padding="md" className={cn(expanded && "border-accent/40")}>
        <div className="flex items-center gap-2">
          <h2 className="min-w-0">
            <button
              type="button"
              aria-expanded={expanded}
              aria-controls={bodyId}
              onClick={() => {
                onExpandedChange(!expanded);
              }}
              className="flex items-center gap-1 rounded-sm text-start text-sm font-semibold hover:text-accent"
            >
              {planet}
              <Icon
                icon={ChevronDown}
                size="xs"
                className={cn("text-muted transition-transform motion-reduce:transition-none", !expanded && "-rotate-90")}
              />
            </button>
          </h2>
          <span className="min-w-0 truncate text-xs text-muted">{name}</span>
          <span className="ms-auto shrink-0 text-xs text-muted">{nodes.length === 1 ? "1 node" : `${String(nodes.length)} nodes`}</span>
        </div>
        <Share name={planet} attacker={attacker} defender={defender} share={share} />
        {missing > 0 && (
          <div>
            <Badge tone="success">{missingLabel(missing)}</Badge>
          </div>
        )}
        {expanded && (
          <ul id={bodyId} aria-label={`${planet} nodes`} className="flex flex-col border-t border-border">
            {nodes.map((node) => (
              <Node key={node.id} node={node} invasion={invasion} rewards={rewards[node.id]} />
            ))}
          </ul>
        )}
      </Card>
    </li>
  );
}

/** What both factions build from the invasions they win. */
function Construction({ construction }: { construction: WsConstruction }) {
  const projects = [
    { faction: "Grineer", project: "Balor Fomorian", built: construction.fomorian },
    { faction: "Corpus", project: "Razorback Armada", built: construction.razorback },
  ];
  return (
    <DetailsCard title="Construction status">
      {(id) => (
        <ul aria-labelledby={id} className="flex flex-col gap-2">
          {projects.map(({ faction, project, built }) => (
            <li key={project} className="flex flex-wrap items-center gap-x-3 text-sm">
              <span className="w-40">{project}</span>
              <Badge>{faction}</Badge>
              <ProgressBar value={built} max={100} label={shareText(built)} name={`${project} construction`} className="ms-auto w-64" />
            </li>
          ))}
        </ul>
      )}
    </DetailsCard>
  );
}

/** Invasions: one card per planet with how the fight stands, as in the game, and what the factions build. A card opens to its nodes. */
export function InvasionsTab({ ws, disclosure }: Pick<TimersTabProps, "ws"> & { disclosure: Disclosure }) {
  const invasions = ws.invasions ?? [];
  if (invasions.length === 0 && !ws.construction) return <EmptyState icon={Swords} title="No invasions right now." />;
  return (
    <div className="flex max-w-5xl flex-col gap-4 p-4 lg:p-6">
      {invasions.length > 0 && (
        <TileGrid min="lg" className="items-start">
          {invasions.map((invasion) => (
            <InvasionCard key={invasion.id} invasion={invasion} {...disclosure(`invasion:${invasion.id}`)} />
          ))}
        </TileGrid>
      )}
      {ws.construction && <Construction construction={ws.construction} />}
    </div>
  );
}
