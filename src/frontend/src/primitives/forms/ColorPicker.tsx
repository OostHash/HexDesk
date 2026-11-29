import { useState } from "react";
import { ColorArea, ColorSlider, ColorThumb, parseColor, SliderTrack, type Color } from "react-aria-components";
import { parseHexColor } from "../../theme/customAccent";
import { cn } from "../cn";
import { Popover } from "../overlay/Popover";
import { fieldVariants } from "./fieldStyles";
import { Input } from "./Input";

type Props = {
  /** The colour as `#rrggbb`. */
  value: string;
  /** Called with `#rrggbb` while the colour is picked or typed. */
  onChange: (hex: string) => void;
  /** Accessible name of the trigger and the panel. */
  label: string;
  className?: string;
};

const THUMB = cn(
  "size-4 rounded-full border-2 border-bg shadow-1 ring-1 ring-text",
  "data-focus-visible:outline-2 data-focus-visible:outline-offset-2 data-focus-visible:outline-focus",
);

const hexOf = (color: Color) => color.toString("hex").toLowerCase();

/**
 * A colour field in the app's own look: a button with a swatch and the hex
 * value opens a panel with a saturation and brightness area, a hue slider and
 * a hex field. The area and the slider follow the arrow keys.
 */
export function ColorPicker({ value, onChange, label, className }: Props) {
  // Kept in HSB, so the hue stays where it was while the colour is grey or black.
  const [color, setColor] = useState(() => parseColor(value).toFormat("hsb"));
  const [draft, setDraft] = useState(value);
  const [shown, setShown] = useState(value);
  if (shown !== value) {
    setShown(value);
    setDraft(value);
    if (hexOf(color) !== value) setColor(parseColor(value).toFormat("hsb"));
  }
  const pick = (next: Color) => {
    setColor(next);
    onChange(hexOf(next));
  };
  return (
    <Popover
      label={label}
      // Opens towards the left: the field usually sits at the end of a row.
      placement="bottom-end"
      className="w-60"
      trigger={(props) => (
        <button
          type="button"
          aria-label={`${label}: ${value}`}
          className={cn(fieldVariants({ size: "sm" }), "inline-flex w-auto items-center gap-2 font-mono", className)}
          {...props}
        >
          <span aria-hidden="true" className="size-3.5 rounded-sm border border-border forced-color-adjust-none" style={{ background: value }} />
          {value}
        </button>
      )}
    >
      {/* The layout lives inside: a display class on the panel itself would keep a closed popover visible. */}
      <div className="flex flex-col gap-3">
        <ColorArea
          aria-label={`${label}: saturation and brightness`}
          value={color}
          onChange={pick}
          colorSpace="hsb"
          xChannel="saturation"
          yChannel="brightness"
          className="h-36 w-full rounded-md forced-color-adjust-none"
        >
          <ColorThumb className={THUMB} />
        </ColorArea>
        <ColorSlider aria-label={`${label}: hue`} value={color} onChange={pick} colorSpace="hsb" channel="hue">
          <SliderTrack className="h-3 w-full rounded-full forced-color-adjust-none">
            <ColorThumb className={cn(THUMB, "top-1/2")} />
          </SliderTrack>
        </ColorSlider>
        <Input
          size="sm"
          aria-label={`${label}: hex`}
          spellCheck={false}
          maxLength={7}
          invalid={parseHexColor(draft) === null}
          value={draft}
          className="font-mono"
          onChange={(event) => {
            setDraft(event.target.value);
            const hex = parseHexColor(event.target.value);
            if (hex !== null) {
              setColor(parseColor(hex).toFormat("hsb"));
              onChange(hex);
            }
          }}
        />
      </div>
    </Popover>
  );
}
