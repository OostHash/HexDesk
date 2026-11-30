import { useState, type ReactNode } from "react";
import { TableScaleContext } from "../primitives/data";
import { ScaleStepper } from "./CardScale";

/**
 * Table size per screen, chosen with − / + and remembered in localStorage
 * (like the card size). It scales the text of every table inside
 * `TableScaleProvider`, so long tables can be made easier to read.
 */
export const TABLE_SCALE = { min: 80, max: 150, step: 10, fallback: 100 } as const;

/** Screens that remember their own table size. */
export type TableScaleScreen = "inventory" | "foundry" | "relics" | "planner" | "listings" | "trades" | "item-window";

const storageKey = (screen: TableScaleScreen) => `hex-table-scale-${screen}`;

const readStored = (screen: TableScaleScreen): number => {
  try {
    const v = Number(localStorage.getItem(storageKey(screen)));
    return Number.isInteger(v) && v >= TABLE_SCALE.min && v <= TABLE_SCALE.max && v % TABLE_SCALE.step === 0 ? v : TABLE_SCALE.fallback;
  } catch {
    return TABLE_SCALE.fallback;
  }
};

/** The remembered table size of a screen, in percent. */
export function useTableScale(screen: TableScaleScreen) {
  const [scale, setScale] = useState(() => readStored(screen));
  const set = (next: number) => {
    const clamped = Math.min(TABLE_SCALE.max, Math.max(TABLE_SCALE.min, next));
    setScale(clamped);
    try {
      localStorage.setItem(storageKey(screen), String(clamped));
    } catch {
      // Storage full or blocked: the choice still holds for this session.
    }
  };
  return [scale, set] as const;
}

/** Gives the tables inside it the chosen size. */
export function TableScaleProvider({ scale, children }: { scale: number; children: ReactNode }) {
  return <TableScaleContext value={scale}>{children}</TableScaleContext>;
}

/** "− 100% +" table size, for view settings or a toolbar. */
export function TableScaleStepper({ value, onChange }: { value: number; onChange: (scale: number) => void }) {
  return (
    <ScaleStepper
      value={value}
      onChange={onChange}
      label="Table size"
      smaller="Smaller table"
      larger="Larger table"
      min={TABLE_SCALE.min}
      max={TABLE_SCALE.max}
      step={TABLE_SCALE.step}
    />
  );
}
