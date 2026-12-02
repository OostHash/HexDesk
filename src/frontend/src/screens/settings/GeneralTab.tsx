import { useAppVersion, useCheckForUpdate, useInstallUpdate, usePendingUpdate } from "../../api/app";
import { useClock } from "../../api/statistics";
import { Button } from "../../primitives/actions";
import { closeActionFrom, minimizeActionFrom, type CloseAction, type MinimizeAction } from "../../domain/settings";
import { clockFormatFrom, type ClockFormat } from "../../domain/statistics";
import { RadioGroup } from "../../primitives/forms";
import { availableChoices, CONTRAST_LABEL, setPreferences, usePreferences } from "../../state/preferences";
import {
  AccentRow,
  DensityRow,
  MemoryScannerBadge,
  MemoryScannerRow,
  OcrModelFilesRow,
  OcrModelsRow,
  TestingRows,
  TextSizeRow,
  ThemeRow,
} from "./controls";
import { NotificationsGroup } from "./NotificationsGroup";
import { ResultText, SettingRow, SettingsGroup, SwitchRow, useSettingsFile } from "./parts";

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

const CLOCK_OPTIONS: ReadonlyArray<{ value: ClockFormat; label: string }> = [
  { value: "auto", label: "Auto" },
  { value: "12h", label: "12h" },
  { value: "24h", label: "24h" },
];
function MemoryScannerGroup() {
  return (
    <SettingsGroup title="Memory scanner" badge={<MemoryScannerBadge />}>
      <MemoryScannerRow />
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

/** Theme, contrast, colours, density, text size and clock. */
function AppearanceGroup() {
  const { settings, set } = useSettingsFile();
  const prefs = usePreferences();
  const { locale } = useClock();
  const clock = clockFormatFrom(settings.clockFormat);
  // Only choices with a token set behind them.
  const choices = availableChoices();
  return (
    <SettingsGroup title="Appearance">
      <ThemeRow />
      <AccentRow />
      {choices.contrasts.length > 1 && (
        <SettingRow group={false} label="Contrast">
          <RadioGroup
            legend="Contrast"
            hideLegend
            appearance="segmented"
            value={prefs.contrast}
            options={choices.contrasts.map((value) => ({ value, label: CONTRAST_LABEL[value] }))}
            onValueChange={(contrast) => {
              setPreferences({ contrast });
            }}
          />
        </SettingRow>
      )}
      <SwitchRow
        label="Colour-blind palette"
        description="Blue and orange instead of green and red for gains and losses, owned and vaulted, success and errors."
        checked={prefs.cvd}
        onCheckedChange={(on) => {
          setPreferences({ cvd: on });
        }}
      />
      <DensityRow />
      <TextSizeRow />
      <SettingRow
        group={false}
        label="Clock format"
        description={`How times are shown throughout the app.${clock === "auto" ? ` System locale: ${locale}.` : ""}`}
      >
        <RadioGroup
          legend="Clock format"
          hideLegend
          appearance="segmented"
          value={clock}
          options={CLOCK_OPTIONS}
          onValueChange={(next) => {
            set({ clockFormat: next });
          }}
        />
      </SettingRow>
    </SettingsGroup>
  );
}

/** The installed version, a check for a new release that installs it from here, and a way back into the welcome screen. */
function HexDeskGroup() {
  const { set } = useSettingsFile();
  const version = useAppVersion();
  const check = useCheckForUpdate();
  const install = useInstallUpdate();
  // The check at start (or an earlier one here) may already have found an update.
  const pending = usePendingUpdate();
  const available = check.data ?? pending;
  const result = check.isError ? (
    <ResultText tone="danger">Update check failed: {String(check.error)}</ResultText>
  ) : install.isError ? (
    <ResultText tone="danger">Update failed: {String(install.error)}</ResultText>
  ) : available ? (
    <ResultText tone="success">Version {available} is available.</ResultText>
  ) : check.isSuccess ? (
    <ResultText tone="success">HexDesk is up to date.</ResultText>
  ) : null;
  return (
    <SettingsGroup title="HexDesk">
      <SettingRow
        label="Check for updates"
        description={`You have version ${version ?? "unknown"}. HexDesk also checks when it starts.`}
        result={result}
      >
        {available ? (
          <Button
            size="sm"
            variant="primary"
            loading={install.isPending}
            onClick={() => {
              install.mutate();
            }}
          >
            {install.isPending ? "Installing…" : "Install and restart"}
          </Button>
        ) : (
          <Button
            size="sm"
            loading={check.isPending}
            onClick={() => {
              check.mutate();
            }}
          >
            {check.isPending ? "Checking…" : "Check now"}
          </Button>
        )}
      </SettingRow>
      <SettingRow
        label="Welcome screen"
        description="Go through the welcome screen again: appearance, memory scanner, overlays, testing and the community."
      >
        <Button
          size="sm"
          onClick={() => {
            set({ onboardingCompleted: false });
          }}
        >
          Show welcome screen again
        </Button>
      </SettingRow>
    </SettingsGroup>
  );
}

/** Most-changed first: how HexDesk looks and behaves, then what it reads from the game, then HexDesk itself. */
export function GeneralTab() {
  const { settings, set } = useSettingsFile();
  return (
    <>
      <AppearanceGroup />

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

      <MemoryScannerGroup />
      <ScreenReadingGroup />
      <TestingGroup />

      <HexDeskGroup />
    </>
  );
}
