import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { clearCatalogue, factoryReset, refreshCatalogue, type CatalogueResult } from "../../api/app";
import { clearImages } from "../../api/catalog";
import { clearInventoryCache, useItemListStatus } from "../../api/inventory";
import { Button } from "../../primitives/actions";
import { ConfirmDialog } from "../../primitives/overlay";
import { ResultText, SettingRow, SettingsGroup } from "./parts";
import { fmt } from "../../patterns/MarketBadges";

type Result = { ok: boolean; text: string } | null;

function CatalogueRefresh() {
  const queryClient = useQueryClient();
  const status = useItemListStatus();
  const [busy, setBusy] = useState<"refresh" | "clear" | null>(null);
  const [result, setResult] = useState<Result>(null);
  const run = (kind: "refresh" | "clear", load: () => Promise<CatalogueResult>) => {
    setBusy(kind);
    setResult(null);
    load()
      .then(
        ({ items, recipes }) => {
          setResult({ ok: true, text: `Loaded ${fmt(items)} items, ${fmt(recipes)} recipes.` });
        },
        (error: unknown) => {
          setResult({ ok: false, text: `Error: ${String(error)}` });
        },
      )
      .finally(() => {
        setBusy(null);
      });
  };
  return (
    <SettingRow
      label="Item database"
      description={status ? `${fmt(status.count)} items · ${fmt(status.recipe_count)} recipes cached` : "Catalogue status unknown"}
      result={result && <ResultText tone={result.ok ? "success" : "danger"}>{result.text}</ResultText>}
    >
      <Button
        size="sm"
        loading={busy === "refresh"}
        disabled={busy !== null}
        onClick={() => {
          run("refresh", () => refreshCatalogue(queryClient, true));
        }}
      >
        {busy === "refresh" ? "Fetching…" : "Refresh catalogue"}
      </Button>
      <Button
        size="sm"
        title="Empty the item database and download all of it again. Your inventory stays."
        loading={busy === "clear"}
        disabled={busy !== null}
        onClick={() => {
          run("clear", () => clearCatalogue(queryClient));
        }}
      >
        {busy === "clear" ? "Fetching…" : "Clear catalogue"}
      </Button>
    </SettingRow>
  );
}

function ClearImages() {
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<Result>(null);
  return (
    <SettingRow
      label="Images"
      description="Remove the stored item images. Each one is downloaded again when you see it."
      result={result && <ResultText tone={result.ok ? "success" : "danger"}>{result.text}</ResultText>}
    >
      <Button
        size="sm"
        loading={busy}
        onClick={() => {
          setBusy(true);
          setResult(null);
          clearImages()
            .then(
              () => {
                setResult({ ok: true, text: "Images removed." });
              },
              (error: unknown) => {
                setResult({ ok: false, text: `Error: ${String(error)}` });
              },
            )
            .finally(() => {
              setBusy(false);
            });
        }}
      >
        Clear images
      </Button>
    </SettingRow>
  );
}

function ClearCache() {
  const queryClient = useQueryClient();
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<Result>(null);
  return (
    <SettingRow
      label="Inventory cache"
      description="Forget all scanned quantities, mods, mastery and the change log. The scanner fills them again."
      result={result && <ResultText tone={result.ok ? "success" : "danger"}>{result.text}</ResultText>}
    >
      <Button
        variant="danger"
        size="sm"
        onClick={() => {
          setResult(null);
          setConfirming(true);
        }}
      >
        Clear cache
      </Button>
      <ConfirmDialog
        open={confirming}
        onClose={() => {
          setConfirming(false);
        }}
        title="Clear the inventory cache?"
        description="Scanned quantities, mods, mastery and the change log are removed. Settings, trades and presets stay."
        confirmLabel="Clear cache"
        destructive
        busy={busy}
        onConfirm={() => {
          setBusy(true);
          clearInventoryCache(queryClient)
            .then(
              () => {
                setResult({ ok: true, text: "Cache cleared." });
              },
              (error: unknown) => {
                setResult({ ok: false, text: `Error: ${String(error)}` });
              },
            )
            .finally(() => {
              setBusy(false);
              setConfirming(false);
            });
        }}
      />
    </SettingRow>
  );
}

function FactoryReset() {
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  return (
    <SettingRow
      label="Factory reset"
      description="Delete all app data (settings, inventory cache, trade log, market prices, warframe.market login) and restart. This cannot be undone."
      result={error && <ResultText tone="danger">{error}</ResultText>}
    >
      <Button
        variant="danger"
        size="sm"
        onClick={() => {
          setError(null);
          setConfirming(true);
        }}
      >
        Reset everything
      </Button>
      <ConfirmDialog
        open={confirming}
        onClose={() => {
          setConfirming(false);
        }}
        title="Reset HexDesk?"
        description="All app data is deleted and HexDesk restarts. This cannot be undone."
        confirmLabel="Reset everything"
        destructive
        busy={busy}
        onConfirm={() => {
          setBusy(true);
          // On success the backend restarts the app; only a failure comes back here.
          factoryReset().catch((e: unknown) => {
            setBusy(false);
            setConfirming(false);
            setError(`Error: ${String(e)}`);
          });
        }}
      />
    </SettingRow>
  );
}

export function DataTab() {
  return (
    <>
      <SettingsGroup title="Cache">
        <CatalogueRefresh />
        <ClearImages />
        <ClearCache />
      </SettingsGroup>
      <SettingsGroup title="Reset">
        <FactoryReset />
      </SettingsGroup>
    </>
  );
}
