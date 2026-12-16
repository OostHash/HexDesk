import { Bug, Code } from "lucide-react";
import { openThirdPartyLicences, useAppVersion, useCheckForUpdate, useInstallUpdate, usePendingUpdate } from "../../api/app";
import { BUG_REPORT_URL, CREDITS_URL, DISCORD_INVITE_URL, LICENSE_URL, openExternal, SOURCE_URL } from "../../api/links";
import { DiscordMark } from "../../patterns/DiscordMark";
import { HexDeskMark } from "../../patterns/HexDeskMark";
import { Button } from "../../primitives/actions";
import { ResultText, SettingRow, SettingsGroup, useSettingsFile } from "./parts";

const open = (url: string) => () => void openExternal(url).catch(() => undefined);

/** The installed version and a check for a new release that installs it from here. */
function Updates() {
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
    <div className="flex flex-col items-center gap-2">
      <div className="flex flex-wrap items-center justify-center gap-3">
        <span className="text-sm text-text tabular-nums">{version ? `Version ${version}` : "Version unknown"}</span>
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
            {check.isPending ? "Checking…" : "Check for updates"}
          </Button>
        )}
      </div>
      {result}
    </div>
  );
}

function Hero() {
  return (
    <div className="flex flex-col items-center gap-5 rounded-xl border border-border bg-surface px-6 py-10 text-center">
      <HexDeskMark className="size-28 text-accent" />
      <div className="flex flex-col gap-1">
        <p className="text-4xl font-semibold text-text">HexDesk</p>
        <p className="text-lg text-muted">The Origin System, Connected.</p>
      </div>
      <p className="max-w-xl text-sm text-muted">A free, open-source companion for Warframe. Built by Tenno, for Tenno.</p>
      <Updates />
      <div className="flex flex-wrap justify-center gap-2">
        <Button onClick={open(DISCORD_INVITE_URL)}>
          <DiscordMark className="size-4" />
          Discord
        </Button>
        <Button leadingIcon={Bug} onClick={open(BUG_REPORT_URL)}>
          Report a bug
        </Button>
        <Button leadingIcon={Code} onClick={open(SOURCE_URL)}>
          Source code
        </Button>
      </div>
    </div>
  );
}

/** Copyright, licence and where HexDesk comes from. README.md names everyone else whose data and tools it uses. */
function Legal() {
  return (
    <footer className="flex flex-col items-center gap-2 text-center text-xs text-muted">
      <p className="max-w-2xl">
        Copyright © 2026 OostHash. HexDesk is free software under the GPLv3 and comes without any warranty. It is derived from FrameForge, copyright ©
        2026 Sikewyrm. HexDesk is not affiliated with Digital Extremes Ltd.; Warframe is their trademark.
      </p>
      <div className="flex flex-wrap justify-center gap-2">
        <Button size="sm" variant="ghost" onClick={open(LICENSE_URL)}>
          Licence
        </Button>
        <Button
          size="sm"
          variant="ghost"
          onClick={() => {
            void openThirdPartyLicences().catch(() => undefined);
          }}
        >
          Third-party licences
        </Button>
        <Button size="sm" variant="ghost" onClick={open(CREDITS_URL)}>
          Credits and data sources
        </Button>
      </div>
    </footer>
  );
}

/** HexDesk itself: its version and updates, where to find the project, and a way back into the welcome screen. */
export function AboutTab() {
  const { set } = useSettingsFile();
  return (
    <>
      <Hero />
      <SettingsGroup title="Setup">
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
      <Legal />
    </>
  );
}
