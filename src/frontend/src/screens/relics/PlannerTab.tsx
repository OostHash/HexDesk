import { ChevronRight } from "lucide-react";
import { useMemo, useState } from "react";
import { useDropData, useDropRates } from "../../api/relics";
import {
  DEFAULT_PLANNER_FILTERS,
  ERAS,
  plannerPresetCodec,
  plannerRows,
  REFINEMENTS,
  REFINEMENT_LABEL,
  type PlannerFilters,
  type PlannerOptions,
  type PlannerRow,
  type Refinement,
  type RelicValue,
} from "../../domain/relics";
import { useFilterPresets } from "../../api/presets";
import { PresetBar } from "../../patterns/PresetBar";
import { FilterSearch, ConceptBadge, ConceptChip } from "../../patterns/FilterControls";
import { TableScaleProvider, TableScaleStepper, useTableScale } from "../../patterns/TableScale";
import { Button } from "../../primitives/actions";
import { Table, type SortingState, type TableColumn } from "../../primitives/data";
import { Chip, EmptyState, Skeleton } from "../../primitives/display";
import { RadioGroup } from "../../primitives/forms";
import { Modal } from "../../primitives/overlay";
import { ItemLink } from "../../patterns/ItemLink";
import { RarityBadge } from "../../patterns/RarityBadge";
import { createFilterStore } from "../../state/filterStore";

const PLANNER_ERAS = ERAS.filter((e) => e !== "Requiem");

const formatValue = (value: number, metric: PlannerOptions["metric"]) =>
  value < 0.05 ? "—" : `${value.toFixed(1)}${metric === "plat" ? "p" : " dc"}`;

function Details({ row, metric, onClose }: { row: PlannerRow | null; metric: PlannerOptions["metric"]; onClose: () => void }) {
  const rates = useDropRates();
  const percent = (rate: number | undefined, digits: number) => (rate === undefined ? "—" : `${(rate * 100).toFixed(digits)}%`);
  return (
    <Modal
      open={row !== null}
      onClose={onClose}
      title={row?.drop.fullName ?? ""}
      description={row ? `Values at ${REFINEMENT_LABEL[row.best]}, the best refinement.` : undefined}
    >
      {row && (
        <div className="flex flex-col gap-3">
          <p className="flex flex-wrap gap-x-4 text-xs text-muted">
            {REFINEMENTS.map((r) => (
              <span key={r}>
                {REFINEMENT_LABEL[r]}: {percent(rates?.[r].Rare, 0)} rare
              </span>
            ))}
          </p>
          <table className="w-full text-sm">
            <caption className="sr-only">Rewards of {row.drop.fullName}</caption>
            <thead>
              <tr className="text-xs text-muted">
                <th scope="col" className="py-1 text-start font-medium">
                  Reward
                </th>
                <th scope="col" className="py-1 text-start font-medium">
                  Rarity
                </th>
                <th scope="col" className="py-1 text-end font-medium">
                  Chance
                </th>
                <th scope="col" className="py-1 text-end font-medium">
                  Value
                </th>
              </tr>
            </thead>
            <tbody>
              {row.drop.rewards.map((reward, i) => (
                <tr key={reward.itemName} className="border-t border-border">
                  <td className="py-1">
                    <ItemLink uniqueName={reward.uniqueName}>{reward.itemName}</ItemLink>
                  </td>
                  <td className="py-1">
                    <RarityBadge rarity={reward.rarity} />
                  </td>
                  <td className="py-1 text-end tabular-nums">{percent(rates?.[row.best][reward.rarity], 2)}</td>
                  <td className="py-1 text-end tabular-nums">{formatValue(row.values[i] ?? 0, metric)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Modal>
  );
}

const filterStore = createFilterStore<PlannerFilters>(DEFAULT_PLANNER_FILTERS);

type Props = { values: ReadonlyMap<string, RelicValue> };

/** Expected value per refinement, for deciding what to refine and run. */
export function PlannerTab({ values }: Props) {
  const drops = useDropData();
  const [filters, setFilters] = filterStore.useFilters();
  // The filters are the planner's options plus the table sort.
  const options: PlannerOptions = filters;
  const sorting: SortingState = filters.sort ? [filters.sort] : [];
  const presets = useFilterPresets(plannerPresetCodec, filters, setFilters, DEFAULT_PLANNER_FILTERS);
  const [detail, setDetail] = useState<PlannerRow | null>(null);
  const [tableScale, setTableScale] = useTableScale("planner");
  const set = (patch: Partial<PlannerOptions>) => {
    setFilters({ ...filters, ...patch });
  };

  const rows = useMemo(() => plannerRows(drops.data ?? [], options, { values }), [drops.data, options, values]);

  const columns = useMemo<Array<TableColumn<PlannerRow>>>(
    () => [
      {
        id: "name",
        header: "Relic",
        sortValue: (r) => r.drop.fullName,
        cell: (r) => (
          <span className="flex min-w-0 flex-col gap-0.5">
            <span className="flex items-center gap-2">
              <Button
                size="sm"
                variant="ghost"
                trailingIcon={ChevronRight}
                aria-haspopup="dialog"
                onClick={() => {
                  setDetail(r);
                }}
              >
                {r.drop.fullName}
              </Button>
              {r.vaulted && <ConceptBadge concept="vaulted" />}
            </span>
            {r.reason && <span className="truncate text-xs text-muted">{r.reason}</span>}
          </span>
        ),
      },
      { id: "owned", header: "Owned", width: "sm", sortValue: (r) => r.owned, cell: (r) => r.owned, align: "end" },
      ...REFINEMENTS.map((ref: Refinement): TableColumn<PlannerRow> => ({
        id: ref,
        header: REFINEMENT_LABEL[ref],
        width: "sm",
        align: "end",
        sortValue: (r) => r.ev[ref],
        cell: (r) =>
          r.best === ref && r.ev[ref] >= 0.05 ? (
            <span className="font-semibold text-success">
              {formatValue(r.ev[ref], options.metric)}
              <span className="sr-only"> (best)</span>
            </span>
          ) : (
            <span className="text-muted">{formatValue(r.ev[ref], options.metric)}</span>
          ),
      })),
      {
        id: "gain",
        header: "Refine gain",
        width: "sm",
        align: "end",
        sortValue: (r) => r.gain,
        cell: (r) => {
          const unit = options.metric === "plat" ? "p" : " dc";
          if (Math.abs(r.gain) < 0.05) return <span className="text-muted">0.0{unit}</span>;
          return (
            <span className={r.gain > 0 ? "text-success" : "text-danger"}>
              {r.gain > 0 ? "+" : ""}
              {r.gain.toFixed(1)}
              {unit}
            </span>
          );
        },
      },
    ],
    [options.metric],
  );

  if (drops.isPending)
    return (
      <div className="p-4 lg:p-6">
        <Skeleton lines={8} />
      </div>
    );
  if (drops.isError)
    return (
      <div className="p-4 lg:p-6">
        <EmptyState title="Drop data is not available." description="Retry on the Relics tab." />
      </div>
    );

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 flex-col gap-2 border-b border-border bg-bg px-4 py-3 lg:px-6">
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <FilterSearch
            clear={presets.clear}
            label="Search planner relics and rewards"
            placeholder="Relic or reward names…"
            value={options.search}
            onValueChange={(search) => {
              set({ search });
            }}
            size="sm"
            className="w-72"
          />
          <RadioGroup
            legend="Metric"
            hideLegend
            appearance="segmented"
            value={options.metric}
            onValueChange={(metric) => {
              set({ metric });
            }}
            options={[
              { value: "plat", label: "Platinum" },
              { value: "ducat", label: "Ducats" },
            ]}
          />
          <RadioGroup
            legend="Squad"
            hideLegend
            appearance="segmented"
            value={String(options.squad) as "1" | "2" | "3" | "4"}
            onValueChange={(squad) => {
              set({ squad: Number(squad) as PlannerOptions["squad"] });
            }}
            options={[
              { value: "1", label: "Solo" },
              { value: "2", label: "2 players" },
              { value: "3", label: "3 players" },
              { value: "4", label: "4 players" },
            ]}
          />
          <div role="group" aria-label="Vault" className="flex items-center gap-1">
            <ConceptChip
              concept="vaulted"
              active={options.vault.includes("vaulted")}
              onActiveChange={() => {
                set({
                  vault: options.vault.includes("vaulted") ? options.vault.filter((value) => value !== "vaulted") : [...options.vault, "vaulted"],
                });
              }}
            />
            <ConceptChip
              concept="vaulted"
              polarity="negative"
              active={options.vault.includes("unvaulted")}
              onActiveChange={() => {
                set({
                  vault: options.vault.includes("unvaulted")
                    ? options.vault.filter((value) => value !== "unvaulted")
                    : [...options.vault, "unvaulted"],
                });
              }}
            />
          </div>
          <div role="group" aria-label="Era" className="flex items-center gap-1">
            <span aria-hidden="true" className="me-1 text-xs text-muted">
              Era
            </span>
            <div className="flex flex-wrap gap-1">
              {PLANNER_ERAS.map((era) => (
                <Chip
                  key={era}
                  active={options.eras.includes(era.toLowerCase())}
                  onActiveChange={() => {
                    const e = era.toLowerCase();
                    set({ eras: options.eras.includes(e) ? options.eras.filter((x) => x !== e) : [...options.eras, e] });
                  }}
                >
                  {era}
                </Chip>
              ))}
            </div>
          </div>
          <div role="group" aria-label="Ownership" className="flex items-center gap-1">
            <ConceptChip
              concept="owned"
              active={options.ownership.includes("owned")}
              onActiveChange={() => {
                set({
                  ownership: options.ownership.includes("owned")
                    ? options.ownership.filter((value) => value !== "owned")
                    : [...options.ownership, "owned"],
                });
              }}
            />
            <ConceptChip
              concept="owned"
              polarity="negative"
              active={options.ownership.includes("notowned")}
              onActiveChange={() => {
                set({
                  ownership: options.ownership.includes("notowned")
                    ? options.ownership.filter((value) => value !== "notowned")
                    : [...options.ownership, "notowned"],
                });
              }}
            />
          </div>
          <div role="group" aria-label="Completion" className="flex items-center gap-1">
            <ConceptChip
              concept="complete"
              active={options.completion.includes("complete")}
              onActiveChange={() => {
                set({
                  completion: options.completion.includes("complete")
                    ? options.completion.filter((value) => value !== "complete")
                    : [...options.completion, "complete"],
                });
              }}
            />
            <ConceptChip
              concept="complete"
              polarity="negative"
              active={options.completion.includes("incomplete")}
              onActiveChange={() => {
                set({
                  completion: options.completion.includes("incomplete")
                    ? options.completion.filter((value) => value !== "incomplete")
                    : [...options.completion, "incomplete"],
                });
              }}
            />
            <Chip
              active={options.ignoreFormaKuva}
              onActiveChange={(ignoreFormaKuva) => {
                set({ ignoreFormaKuva });
              }}
            >
              Count Forma/Kuva as complete
            </Chip>
          </div>
          <TableScaleStepper value={tableScale} onChange={setTableScale} />
          <p aria-live="polite" className="ms-auto text-xs text-muted tabular-nums">
            {rows.length} relics
          </p>
        </div>
        <PresetBar model={presets} label="Planner" />
      </div>

      <TableScaleProvider scale={tableScale}>
        <Table
          label="Relic planner"
          columns={columns}
          data={rows}
          getRowId={(r) => r.drop.fullName}
          sorting={sorting}
          onSortingChange={(next) => {
            const [first] = next;
            setFilters({ ...filters, sort: first ? { id: first.id, desc: first.desc } : null });
          }}
          className="min-h-0 flex-1 rounded-none border-0"
          empty={<EmptyState title="No relics match." description="Change the search or filters." />}
        />
      </TableScaleProvider>
      <Details
        row={detail}
        metric={options.metric}
        onClose={() => {
          setDetail(null);
        }}
      />
    </div>
  );
}
