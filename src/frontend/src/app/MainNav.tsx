import { PanelLeftClose, PanelLeftOpen, type LucideIcon } from "lucide-react";
import { useEffect, useRef, type ComponentProps } from "react";
import { setMainWindowMinHeight, usePendingUpdate } from "../api/app";
import { isTauri } from "../api/env";
import { BUG_REPORT_URL, DISCORD_INVITE_URL, openExternal } from "../api/links";
import { cn } from "../primitives/cn";
import { Icon, type IconSize } from "../primitives/display";
import { SidebarItem } from "../primitives/navigation";
import { Tooltip, type TooltipTriggerProps } from "../primitives/overlay";
import { HexDeskMark } from "../patterns/HexDeskMark";
import { FOOTER_ICONS } from "../patterns/navIcons";
import type { ScreenId } from "../state/history";
import { usePreferences } from "../state/preferences";
import { navFitHeight } from "./navFitHeight";
import { useNavCollapsed } from "./navCollapsed";

export type NavScreen = { id: ScreenId; label: string; icon: LucideIcon };

// Narrow windows always get icons only; the collapse toggle decides for wider ones.
const ICON_ONLY_ITEM = "justify-center gap-3 px-0 [&>span]:hidden";
const RESPONSIVE_ITEM = "justify-center gap-3 px-0 md:justify-start md:px-3 [&>span]:hidden md:[&>span]:inline";

/** Screens are the main navigation; support and settings sit smaller below them. */
const ITEM_KIND = {
  screen: { iconSize: "xl", className: "h-14 text-lg" },
  secondary: { iconSize: "lg", className: "h-10 text-sm" },
} as const satisfies Record<string, { iconSize: IconSize; className: string }>;

/** The label is already the accessible name; aria-describedby would only repeat it. */
function withoutDescription({ style, onPointerEnter, onPointerLeave, onFocus, onBlur }: TooltipTriggerProps) {
  return { style, onPointerEnter, onPointerLeave, onFocus, onBlur };
}

type ItemProps = Omit<ComponentProps<typeof SidebarItem>, "label" | "icon" | "aria-label" | "className"> & {
  label: string;
  icon: LucideIcon;
  kind: keyof typeof ITEM_KIND;
  collapsed: boolean;
};

/** A navigation entry that names itself in a tooltip whenever its label is hidden. */
function NavItem({ label, icon, kind, collapsed, ...rest }: ItemProps) {
  return (
    <Tooltip content={label} placement="right" delay={150} className={collapsed ? "" : "md:hidden"}>
      {(trigger) => (
        <SidebarItem
          {...rest}
          {...withoutDescription(trigger)}
          label={label}
          icon={icon}
          iconSize={ITEM_KIND[kind].iconSize}
          aria-label={label}
          className={cn(collapsed ? ICON_ONLY_ITEM : RESPONSIVE_ITEM, ITEM_KIND[kind].className)}
        />
      )}
    </Tooltip>
  );
}

type Props = {
  screens: readonly NavScreen[];
  current: string;
  onSelect: (id: ScreenId) => void;
  settingsOpen: boolean;
  onOpenSettings: () => void;
  /** Opens the HexDesk page of Settings: version, updates and credits. */
  onOpenAbout: () => void;
};

/**
 * Keeps the window tall enough for the whole navigation: measured from the
 * navigation itself and times the text size, since the text size zooms the
 * window. Measured again when the navigation or the window changes, and when
 * the window comes back from the tray, since a height measured while it was
 * minimized, maximized or hidden is not applied.
 */
function useNavMinHeight() {
  const ref = useRef<HTMLElement>(null);
  const { textScale } = usePreferences();
  useEffect(() => {
    const el = ref.current;
    if (!el || !isTauri()) return;
    let last = 0;
    const fit = () => {
      const height = Math.ceil(navFitHeight(el) * textScale);
      if (height === last) return;
      last = height;
      void setMainWindowMinHeight(height)
        .catch(() => false)
        .then((applied) => {
          if (!applied && last === height) last = 0;
        });
    };
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(el);
    for (const child of el.children) observer.observe(child);
    window.addEventListener("resize", fit);
    document.addEventListener("visibilitychange", fit);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", fit);
      document.removeEventListener("visibilitychange", fit);
    };
  }, [textScale]);
  return ref;
}

/** The main window's sidebar: screens, then support and settings at the bottom. */
export function MainNav({ screens, current, onSelect, settingsOpen, onOpenSettings, onOpenAbout }: Props) {
  const [collapsed, setCollapsed] = useNavCollapsed();
  const update = usePendingUpdate();
  const aboutLabel = update ? "About HexDesk, update available" : "About HexDesk";
  const toggleLabel = collapsed ? "Expand navigation" : "Collapse navigation";
  const nav = useNavMinHeight();
  return (
    <nav
      ref={nav}
      aria-label="Main"
      data-collapsed={collapsed || undefined}
      className={cn("flex w-20 shrink-0 flex-col gap-4 border-e border-border bg-nav p-2", !collapsed && "md:w-64")}
    >
      <button
        type="button"
        aria-label={aboutLabel}
        title={aboutLabel}
        className={cn(
          "flex items-center justify-center gap-2.5 rounded-md pt-1 text-xl font-semibold hover:bg-hover",
          !collapsed && "md:justify-start md:px-2",
        )}
        onClick={onOpenAbout}
      >
        {/* A div, not a span: the label beside it is the span that hides when collapsed. */}
        <div className="relative shrink-0">
          <HexDeskMark className="size-12 text-accent" />
          {update && <div aria-hidden="true" className="absolute end-0 top-0 size-3 rounded-full bg-danger ring-2 ring-nav" />}
        </div>
        <span className={cn("hidden", !collapsed && "md:inline")}>HexDesk</span>
      </button>
      {/* Only the screens scroll in a short window, so Report a bug and Settings stay reachable. */}
      <ul className="scrollbar-thin flex min-h-0 flex-col gap-0.5 overflow-y-auto">
        {screens.map((s) => (
          <li key={s.id}>
            <NavItem
              active={current === s.id}
              label={s.label}
              icon={s.icon}
              kind="screen"
              collapsed={collapsed}
              onClick={() => {
                onSelect(s.id);
              }}
            />
          </li>
        ))}
      </ul>
      {/* The empty space between the lists is the toggle. Narrow windows are always collapsed, so it is hidden there. */}
      <Tooltip content={toggleLabel} placement="right" delay={150}>
        {(trigger) => (
          <button
            type="button"
            aria-label={toggleLabel}
            className="group hidden min-h-control-md flex-1 items-end justify-center rounded-md pb-1 text-muted hover:text-text md:flex"
            onClick={() => {
              setCollapsed(!collapsed);
            }}
            {...withoutDescription(trigger)}
          >
            <Icon
              icon={collapsed ? PanelLeftOpen : PanelLeftClose}
              size="md"
              className="opacity-0 group-hover:opacity-100 group-focus-visible:opacity-100"
            />
          </button>
        )}
      </Tooltip>
      <ul aria-label="Support and settings" className="mt-auto flex flex-col gap-0.5 border-t border-border pt-2">
        {/* The community by default; reporting a bug where it fits, while Settings is open. */}
        <li>
          {settingsOpen ? (
            <NavItem
              key="bug"
              active={false}
              label="Report a bug"
              icon={FOOTER_ICONS.bug}
              kind="secondary"
              collapsed={collapsed}
              onClick={() => {
                void openExternal(BUG_REPORT_URL).catch(() => undefined);
              }}
            />
          ) : (
            <NavItem
              key="discord"
              active={false}
              label="Discord"
              icon={FOOTER_ICONS.discord}
              kind="secondary"
              collapsed={collapsed}
              onClick={() => {
                void openExternal(DISCORD_INVITE_URL).catch(() => undefined);
              }}
            />
          )}
        </li>
        <li>
          <NavItem
            active={settingsOpen}
            label="Settings"
            icon={FOOTER_ICONS.settings}
            kind="secondary"
            collapsed={collapsed}
            onClick={onOpenSettings}
          />
        </li>
      </ul>
    </nav>
  );
}
