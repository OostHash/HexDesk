import { CircleCheck, Gamepad2, Hammer, Swords, Zap } from "lucide-react";
import { useMemo, useState } from "react";
import { useCreditsStyle } from "../../api/credits";
import { useFoundryBuilding, useFoundryTracking } from "../../api/foundry";
import { defaultExpanded, recipeTree, type Need, type Recipe, type RecipeTreeNode } from "../../domain/foundry";
import { craftingOf, formatDuration, type ComponentView, type FoundryView } from "../../domain/items";
import { FactList } from "../../patterns/InfoBlocks";
import { TrackButton } from "../../patterns/TrackButton";
import { Tree, type TreeNode } from "../../primitives/data";
import { Alert, Badge, EmptyState } from "../../primitives/display";
import { Tab, TabList, TabPanel, Tabs } from "../../primitives/navigation";
import type { SectionContext } from "../../state/itemInfo";
import { CraftingTable } from "./sections";
import { ItemLink } from "../../patterns/ItemLink";

const fmt = (n: number) => n.toLocaleString("en-US");

const toTreeNodes = (nodes: readonly RecipeTreeNode[]): TreeNode[] =>
  nodes.map((node) => ({
    key: node.key,
    label: node.label,
    content: (
      <ItemLink uniqueName={node.uniqueName} className="truncate">
        {node.label}
      </ItemLink>
    ),
    status: node.status,
    detail: `${fmt(node.owned)} / ${fmt(node.needed)}${node.owned < node.needed ? ` · −${fmt(node.needed - node.owned)}` : ""}`,
    ...(node.children ? { children: toTreeNodes(node.children) } : {}),
  }));

function MissingMaterials({ name, needs }: { name: string; needs: readonly Need[] }) {
  if (needs.length === 0) return <EmptyState icon={CircleCheck} title="You have everything needed." />;
  return (
    <table className="w-full text-sm">
      <caption className="sr-only">Missing for {name}</caption>
      <thead className="text-xs text-muted">
        <tr>
          <th scope="col" className="py-1 text-start font-medium">
            Item
          </th>
          <th scope="col" className="py-1 text-end font-medium">
            Owned / needed
          </th>
          <th scope="col" className="py-1 text-end font-medium">
            Short
          </th>
        </tr>
      </thead>
      <tbody>
        {needs.map((need) => (
          <tr key={need.unique_name} className="border-t border-border">
            <td className="py-1.5">
              <ItemLink uniqueName={need.unique_name}>{need.name}</ItemLink>
            </td>
            <td className="py-1.5 text-end tabular-nums">
              {fmt(need.owned)} / {fmt(need.needed)}
            </td>
            <td className="py-1.5 text-end text-danger tabular-nums">−{fmt(need.short)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

type Mode = "tree" | "needs" | "components";

function RecipeDetails({ name, recipe, components }: { name: string; recipe: Recipe; components: readonly ComponentView[] }) {
  const [mode, setMode] = useState<Mode>("tree");
  const tree = useMemo(() => recipeTree(recipe.components), [recipe.components]);
  const hasComponents = components.length > 0;
  return (
    <Tabs selectedKey={mode === "components" && !hasComponents ? "tree" : mode} onSelectionChange={setMode}>
      <TabList label="Recipe view" appearance="pills">
        <Tab id="tree">Full tree</Tab>
        <Tab id="needs">What I need</Tab>
        {hasComponents && <Tab id="components">Components</Tab>}
      </TabList>
      <TabPanel id="tree">
        <Tree label={`Recipe of ${name}`} nodes={toTreeNodes(tree)} defaultExpandedKeys={defaultExpanded(tree)} />
      </TabPanel>
      <TabPanel id="needs">
        <MissingMaterials name={name} needs={recipe.shopping} />
      </TabPanel>
      {hasComponents && (
        <TabPanel id="components">
          <CraftingTable components={components} />
        </TabPanel>
      )}
    </Tabs>
  );
}

export function FoundryTrackingControl({ id, name }: { id: string; name: string }) {
  const { tracked, toggleTrack } = useFoundryTracking();
  return (
    <TrackButton
      name={name}
      tracked={tracked.has(id)}
      onToggle={() => {
        toggleTrack(id);
      }}
    />
  );
}

function CraftingStatus({ id, ready }: { id: string; ready: boolean }) {
  const building = useFoundryBuilding().has(id);
  if (building) {
    return (
      <Badge tone="info" icon={Hammer} className="self-start">
        Building in the Foundry
      </Badge>
    );
  }
  return (
    ready && (
      <Badge tone="accent" icon={Zap} className="self-start">
        Ready to build
      </Badge>
    )
  );
}

/** Crafting and acquisition for a catalogue item, wherever its window was opened. */
export function ItemCrafting({ foundry, ctx }: { foundry: FoundryView | null; ctx: SectionContext }) {
  const { target, details, components } = ctx;
  const { name, uniqueName } = target;
  const { name: creditsName } = useCreditsStyle();
  const crafting = craftingOf(details);
  const recipe = foundry?.kind === "recipe" ? foundry.recipe : null;
  return (
    <div className="flex flex-col gap-3">
      {foundry && <CraftingStatus id={uniqueName} ready={recipe?.ready ?? false} />}
      {foundry?.kind === "conversion" ? (
        <Alert tone="info" title="Not built in the Foundry">
          <span className="inline-flex items-center gap-1">
            <Swords aria-hidden="true" className="size-4" />
            {name} is obtained by converting a {foundry.from}.
          </span>
        </Alert>
      ) : foundry?.kind === "acquired" ? (
        <Alert tone="info" title="Acquired in-game">
          <span className="inline-flex items-center gap-1">
            <Gamepad2 aria-hidden="true" className="size-4" />
            {name} is acquired in-game.
          </span>
        </Alert>
      ) : (
        <>
          {crafting && (
            <FactList
              rows={[
                [creditsName, crafting.build_price === null ? null : fmt(crafting.build_price)],
                ["Build time", crafting.build_time === null ? null : formatDuration(crafting.build_time)],
                ["Makes", crafting.build_quantity === null ? null : fmt(crafting.build_quantity)],
              ]}
            />
          )}
          {recipe ? <RecipeDetails name={name} recipe={recipe} components={components} /> : <CraftingTable components={components} />}
        </>
      )}
    </div>
  );
}
