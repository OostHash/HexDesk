import { useCreditsStyle } from "../../api/credits";
import { CREDITS_STYLE, CREDITS_STYLES, creditsStyleFrom } from "../../domain/credits";
import { Select } from "../../primitives/forms";
import { toast } from "../../primitives/overlay";

/** Picks the name and icon Credits have everywhere in the app; Settings → Appearance has the same choice. */
export function CreditsSelect() {
  const { style, loaded, setStyle } = useCreditsStyle();
  return (
    <Select
      size="sm"
      aria-label="Show as"
      title="Show as"
      value={style}
      disabled={!loaded}
      onChange={(event) => {
        setStyle(creditsStyleFrom(event.target.value), (error) =>
          toast({ title: "Could not save the choice", description: error.message, tone: "danger" }),
        );
      }}
    >
      {CREDITS_STYLES.map((id) => (
        <option key={id} value={id}>
          {CREDITS_STYLE[id].name}
        </option>
      ))}
    </Select>
  );
}
