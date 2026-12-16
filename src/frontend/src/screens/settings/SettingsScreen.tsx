import { ChevronRight } from "lucide-react";
import { useId, type ComponentType } from "react";
import { useAppVersion, usePendingUpdate } from "../../api/app";
import { HexDeskMark } from "../../patterns/HexDeskMark";
import { cn } from "../../primitives/cn";
import { Icon } from "../../primitives/display";
import { SidebarItem } from "../../primitives/navigation";
import type { SettingsTab } from "../../state/history";
import { AboutTab } from "./AboutTab";
import { AppearanceTab } from "./AppearanceTab";
import { ConsoleTab } from "./ConsoleTab";
import { DataTab } from "./DataTab";
import { DebuggingTab } from "./DebuggingTab";
import { FiltersTab } from "./FiltersTab";
import { GeneralTab } from "./GeneralTab";
import { MarketTab } from "./MarketTab";
import { OverlaysTab } from "./OverlaysTab";

/** Every category, in navigator order. `devOnly` ones are left out of release builds. */
export const SETTINGS_TABS = [
  { id: "general", label: "General", Panel: GeneralTab },
  { id: "appearance", label: "Appearance", Panel: AppearanceTab },
  { id: "overlays", label: "Overlays", Panel: OverlaysTab },
  { id: "market", label: "Market", Panel: MarketTab },
  { id: "filters", label: "Filters", Panel: FiltersTab },
  { id: "data", label: "Data", Panel: DataTab },
  { id: "debugging", label: "Debugging", Panel: DebuggingTab, devOnly: true },
  { id: "console", label: "Console", Panel: ConsoleTab },
] as const satisfies readonly { id: SettingsTab; label: string; Panel: ComponentType; devOnly?: boolean }[];

/** Opened from the HexDesk block below the categories instead of from the list. */
const ABOUT_TAB = { id: "about", label: "About HexDesk", Panel: AboutTab } as const;

// Debugging holds developer pages; release builds export diagnostics from the console instead.
const VISIBLE_TABS = SETTINGS_TABS.filter((t) => !("devOnly" in t) || import.meta.env.DEV);

type Props = {
  tab: SettingsTab;
  onTabChange: (tab: SettingsTab) => void;
};

/**
 * Settings as a screen: the categories in a navigator column, like the
 * Inventory and Foundry navigators, and the chosen category beside it. The
 * logo and app version at the bottom of the navigator open the HexDesk page.
 */
export function SettingsScreen({ tab, onTabChange }: Props) {
  const version = useAppVersion();
  const update = usePendingUpdate();
  const headingId = useId();
  const onAbout = tab === ABOUT_TAB.id;
  const current = onAbout ? ABOUT_TAB : (VISIBLE_TABS.find((t) => t.id === tab) ?? SETTINGS_TABS[0]);
  return (
    <div className="flex min-h-0 flex-1">
      <nav aria-label="Settings" className="flex w-52 shrink-0 flex-col gap-0.5 overflow-y-auto border-e border-border p-2">
        <ul className="flex flex-col gap-0.5">
          {VISIBLE_TABS.map((t) => (
            <li key={t.id}>
              <SidebarItem
                active={t.id === current.id}
                label={t.label}
                onClick={() => {
                  onTabChange(t.id);
                }}
              />
            </li>
          ))}
        </ul>
        <div className="mt-auto border-t border-border pt-2">
          <button
            type="button"
            aria-current={onAbout ? "page" : undefined}
            className={cn("flex w-full items-center gap-2.5 rounded-md px-3 py-2 text-start text-text hover:bg-hover", onAbout && "bg-selected")}
            onClick={() => {
              onTabChange(ABOUT_TAB.id);
            }}
          >
            <HexDeskMark className="size-8" />
            <span className="flex flex-1 flex-col leading-tight">
              <span className="text-base font-semibold">
                <span className="sr-only">About </span>HexDesk
              </span>
              <span className="text-sm tabular-nums">{version ? `Version ${version}` : "Version unknown"}</span>
            </span>
            {update && (
              <span className="size-2 shrink-0 rounded-full bg-danger">
                <span className="sr-only">Update available</span>
              </span>
            )}
            <Icon icon={ChevronRight} size="sm" className="shrink-0 text-muted" />
          </button>
        </div>
      </nav>
      <div className="min-h-0 min-w-0 flex-1 overflow-y-auto">
        {/* One column for every category, capped so labels stay within reach of their controls on wide windows. */}
        <section aria-labelledby={headingId} className="mx-auto flex max-w-5xl flex-col gap-6 px-6 py-5">
          {/* The HexDesk page shows the name large itself. */}
          <h2 id={headingId} className={cn("text-lg font-semibold", onAbout && "sr-only")}>
            {current.label}
          </h2>
          <current.Panel key={current.id} />
        </section>
      </div>
    </div>
  );
}
