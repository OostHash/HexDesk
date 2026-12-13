import { useClock } from "../../api/statistics";
import { CREDITS_STYLE, CREDITS_STYLES, creditsStyleFrom } from "../../domain/credits";
import { clockFormatFrom, type ClockFormat } from "../../domain/statistics";
import { FormField, RadioGroup, Select } from "../../primitives/forms";
import { availableChoices, CONTRAST_LABEL, setPreferences, usePreferences } from "../../state/preferences";
import { AccentRow, DensityRow, TextSizeRow, ThemeRow } from "./controls";
import { SettingRow, SettingsGroup, SwitchRow, useSettingsFile } from "./parts";

const CLOCK_OPTIONS: ReadonlyArray<{ value: ClockFormat; label: string }> = [
  { value: "auto", label: "Auto" },
  { value: "12h", label: "12h" },
  { value: "24h", label: "24h" },
];

function ColoursGroup() {
  const prefs = usePreferences();
  // Only choices with a token set behind them.
  const choices = availableChoices();
  return (
    <SettingsGroup title="Colours">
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
    </SettingsGroup>
  );
}

function DisplayGroup() {
  const { settings, set } = useSettingsFile();
  const { locale } = useClock();
  const clock = clockFormatFrom(settings.clockFormat);
  return (
    <SettingsGroup title="Display">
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
      <FormField
        layout="row"
        label="Show Credits as"
        description="Höllvania calls Credits Höllars and Fornax calls them Bits. It is one balance: only the name and icon change."
      >
        <Select
          className="w-56"
          value={creditsStyleFrom(settings.creditsStyle)}
          onChange={(event) => {
            set({ creditsStyle: event.target.value });
          }}
        >
          {CREDITS_STYLES.map((id) => (
            <option key={id} value={id}>
              {CREDITS_STYLE[id].name}
            </option>
          ))}
        </Select>
      </FormField>
    </SettingsGroup>
  );
}

/** How HexDesk looks: its colours, then sizes, times and names. */
export function AppearanceTab() {
  return (
    <>
      <ColoursGroup />
      <DisplayGroup />
    </>
  );
}
