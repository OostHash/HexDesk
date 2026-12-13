import { useInventorySource } from "../../api/inventorySource";
import { closeActionFrom, minimizeActionFrom, type CloseAction, type MinimizeAction } from "../../domain/settings";
import { INVENTORY_NOTICE } from "../../domain/status";
import { RadioGroup } from "../../primitives/forms";
import { MemoryScannerBadge, MemoryScannerRow, OcrModelFilesRow, OcrModelsRow, TestingRows } from "./controls";
import { NotificationsGroup } from "./NotificationsGroup";
import { SettingRow, SettingsGroup, SwitchRow, useSettingsFile } from "./parts";

const CLOSE_OPTIONS: ReadonlyArray<{ value: CloseAction; label: string }> = [
  { value: "ask", label: "Ask" },
  { value: "tray", label: "Minimize to tray" },
  { value: "quit", label: "Quit" },
];

const MINIMIZE_OPTIONS: ReadonlyArray<{ value: MinimizeAction; label: string }> = [
  { value: "taskbar", label: "Taskbar" },
  { value: "tray", label: "Tray" },
];

/** What closing and minimizing the main window do, and how HexDesk starts. */
function StartupGroup() {
  const { settings, set } = useSettingsFile();
  return (
    <SettingsGroup title="Startup and closing">
      <SettingRow
        group={false}
        label="On close"
        description="In the tray, HexDesk keeps running: overlays, the trade watcher, timers and notifications carry on."
      >
        <RadioGroup
          legend="On close"
          hideLegend
          appearance="segmented"
          value={closeActionFrom(settings.closeAction)}
          options={CLOSE_OPTIONS}
          onValueChange={(closeAction) => {
            set({ closeAction });
          }}
        />
      </SettingRow>
      <SettingRow group={false} label="On minimize" description="Where the window goes when you minimize it.">
        <RadioGroup
          legend="On minimize"
          hideLegend
          appearance="segmented"
          value={minimizeActionFrom(settings.minimizeAction)}
          options={MINIMIZE_OPTIONS}
          onValueChange={(minimizeAction) => {
            set({ minimizeAction });
          }}
        />
      </SettingRow>
      <SwitchRow
        label="Start with Windows"
        description="Start HexDesk when you sign in to Windows."
        checked={settings.startWithWindows === true}
        onCheckedChange={(on) => {
          set({ startWithWindows: on });
        }}
      />
      <SwitchRow
        label="Start minimized"
        description="Start in the tray without showing the window, also when you open HexDesk yourself."
        checked={settings.startMinimized === true}
        onCheckedChange={(on) => {
          set({ startMinimized: on });
        }}
      />
    </SettingsGroup>
  );
}

/** The memory scanner switch and, while the inventory is missing or no longer updated, what that takes. */
function MemoryScannerGroup() {
  const notice = useInventorySource();
  return (
    <SettingsGroup title="Memory scanner" badge={<MemoryScannerBadge />}>
      <MemoryScannerRow />
      {notice && (
        <div role="status" className="flex flex-col gap-0.5 text-xs text-muted">
          <p className="font-medium text-text">{INVENTORY_NOTICE[notice].title}</p>
          <p>{INVENTORY_NOTICE[notice].text}</p>
        </div>
      )}
    </SettingsGroup>
  );
}

function ScreenReadingGroup() {
  return (
    <SettingsGroup title="Screen reading">
      <OcrModelsRow />
      <OcrModelFilesRow />
    </SettingsGroup>
  );
}

function TestingGroup() {
  return (
    <SettingsGroup title="Testing">
      <TestingRows />
    </SettingsGroup>
  );
}

/** What HexDesk reads from the game comes first, since most screens need it; then how HexDesk behaves, and testing. */
export function GeneralTab() {
  const { settings, set } = useSettingsFile();
  return (
    <>
      <MemoryScannerGroup />
      <ScreenReadingGroup />

      <StartupGroup />

      <SettingsGroup title="Windows">
        <SwitchRow
          label="Modular window in its own window"
          description="Detach the modular window from the main window into a window you can place anywhere."
          checked={settings.modularPopout === true}
          onCheckedChange={(on) => {
            set({ modularPopout: on });
          }}
        />
        <SwitchRow
          label="Changelog in its own window"
          description="Detach the changelog from the bottom of the main window into a window you can place anywhere."
          checked={settings.changelogPopout === true}
          onCheckedChange={(on) => {
            set({ changelogPopout: on });
          }}
        />
      </SettingsGroup>

      <NotificationsGroup />
      <TestingGroup />
    </>
  );
}
