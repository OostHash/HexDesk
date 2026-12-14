import { EyeOff, ListFilter, Sparkles } from "lucide-react";
import { useId, useState } from "react";
import { ensureNotificationPermission } from "../../api/notifications";
import { useWatchedFissures } from "../../api/worldstate";
import { boardFissures, fissureKey, matchesFissureFilter, NO_FISSURE_FILTER, type FissureFilter, type FissureWatch } from "../../domain/fissures";
import type { WorldState } from "../../domain/worldstate.types";
import { ScreenSection } from "../../patterns/ScreenSection";
import { Button } from "../../primitives/actions";
import { Alert, Badge, EmptyState, Icon } from "../../primitives/display";
import { RadioGroup, Select } from "../../primitives/forms";
import { FissureBoard } from "./components/FissureBoard";
import { FissureDetails } from "./components/FissureDetails";
import { WatchPanel } from "./components/WatchPanel";
import { useDetailsFocus } from "./useDetailsFocus";

type Props = {
  ws: WorldState;
  now: number;
  /** The screen keeps the filter and the open fissure, so they survive a switch to another tab. */
  filter: FissureFilter;
  onFilterChange: (filter: FissureFilter) => void;
  /** The key of the fissure whose details are open; null for the board. */
  selected: string | null;
  onSelect: (key: string | null) => void;
  watches: readonly FissureWatch[];
  notificationsEnabled: boolean;
  onAddWatch: (watch: Omit<FissureWatch, "id">) => void;
  onRemoveWatch: (id: string) => void;
  onNotificationsChange: (enabled: boolean) => void;
};

const MODES = [
  ["all", "All"],
  ["normal", "Normal"],
  ["hard", "Steel Path"],
  ["storm", "Storms"],
] as const satisfies ReadonlyArray<readonly [FissureFilter["mode"], string]>;

/** Fissures: the active void fissures per relic tier, filters, and the watch editor. */
export function FissuresTab(props: Props) {
  const { ws, now, filter, onFilterChange, selected, onSelect, watches, notificationsEnabled, onAddWatch, onRemoveWatch, onNotificationsChange } =
    props;
  const [panelOpen, setPanelOpen] = useState(false);
  const [permissionDenied, setPermissionDenied] = useState(false);
  const panelId = useId();
  const { listRef, backRef, onUse } = useDetailsFocus(selected);

  const fissures = boardFissures(ws, now);
  const shown = fissures.filter((fissure) => matchesFissureFilter(fissure, filter));
  const watched = new Set(useWatchedFissures().map(fissureKey));
  const hiddenMatches = fissures.filter((fissure) => watched.has(fissure.key) && !matchesFissureFilter(fissure, filter)).length;
  // A chosen mission stays in the list when its last fissure ends, so the filter never changes by itself.
  const missionTypes = [...new Set([...fissures.map((f) => f.missionType), ...(filter.missionType ? [filter.missionType] : [])])].sort();

  const askPermission = async () => {
    const granted = await ensureNotificationPermission();
    setPermissionDenied(!granted);
    return granted;
  };

  const addWatch = async (watch: Omit<FissureWatch, "id">) => {
    onAddWatch(watch);
    // Ask now, while the user is thinking about alerts, not from the poll loop.
    if (notificationsEnabled) await askPermission();
  };
  const changeNotifications = async (enabled: boolean) => {
    // Turn the switch back off when the OS refuses, instead of promising alerts that cannot arrive.
    onNotificationsChange(enabled && (await askPermission()));
  };
  const blocked = permissionDenied && (
    <Alert tone="warning" title="Notifications are blocked">
      Allow notifications for HexDesk in Windows settings to get fissure alerts.
    </Alert>
  );

  const open = fissures.find((fissure) => fissure.key === selected);
  if (open) {
    return (
      <>
        <FissureDetails
          fissure={open}
          now={now}
          backRef={backRef}
          onBack={() => {
            onUse(open.key);
            onSelect(null);
          }}
          watches={watches}
          watched={watched.has(open.key)}
          onAddWatch={(watch) => void addWatch(watch)}
          onRemoveWatch={onRemoveWatch}
          notificationsEnabled={notificationsEnabled}
          onEnableNotifications={() => void changeNotifications(true)}
        />
        {blocked && <div className="px-4 lg:px-6">{blocked}</div>}
      </>
    );
  }

  return (
    <ScreenSection
      title="Void Fissures"
      actions={
        <Button
          size="sm"
          variant={panelOpen ? "secondary" : "ghost"}
          leadingIcon={ListFilter}
          aria-expanded={panelOpen}
          aria-controls={panelId}
          onClick={() => {
            setPanelOpen(!panelOpen);
          }}
        >
          Watches
          {watches.length > 0 && <Badge tone="accent">{watches.length}</Badge>}
        </Button>
      }
    >
      {panelOpen && (
        <div id={panelId} className="mb-3 flex flex-col gap-3">
          <WatchPanel
            watches={watches}
            notificationsEnabled={notificationsEnabled}
            onRemove={onRemoveWatch}
            onAdd={addWatch}
            onNotificationsChange={changeNotifications}
          />
          {blocked}
        </div>
      )}
      <div className="mb-4 flex flex-wrap items-center gap-3">
        <RadioGroup
          legend="Fissure mode"
          hideLegend
          appearance="segmented"
          value={filter.mode}
          onValueChange={(mode) => {
            onFilterChange({ ...filter, mode });
          }}
          options={MODES.map(([value, label]) => ({
            value,
            label: (
              <>
                {label}{" "}
                <span className="text-muted tabular-nums">
                  {fissures.filter((fissure) => matchesFissureFilter(fissure, { ...filter, mode: value })).length}
                </span>
              </>
            ),
          }))}
        />
        <Select
          size="sm"
          aria-label="Mission type"
          className="w-44"
          value={filter.missionType ?? ""}
          onChange={(event) => {
            onFilterChange({ ...filter, missionType: event.target.value || null });
          }}
        >
          <option value="">All missions</option>
          {missionTypes.map((missionType) => (
            <option key={missionType} value={missionType}>
              {missionType}
            </option>
          ))}
        </Select>
        {hiddenMatches > 0 && (
          <span className="flex items-center gap-2 text-xs text-muted">
            <Icon icon={EyeOff} size="xs" />
            <span>{hiddenMatches === 1 ? "1 watched fissure is hidden" : `${String(hiddenMatches)} watched fissures are hidden`}</span>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => {
                onFilterChange(NO_FISSURE_FILTER);
              }}
            >
              Show all
            </Button>
          </span>
        )}
      </div>
      {shown.length === 0 ? (
        <EmptyState icon={Sparkles} title={fissures.length === 0 ? "No active fissures." : "No active fissures for this filter."} />
      ) : (
        <div ref={listRef}>
          <FissureBoard
            fissures={shown}
            watched={watched}
            now={now}
            onOpen={(key) => {
              onUse(key);
              onSelect(key);
            }}
          />
        </div>
      )}
    </ScreenSection>
  );
}
