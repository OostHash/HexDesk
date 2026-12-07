export type SearchGroup = readonly string[];

export type SearchField = {
  label: string;
  values: readonly string[];
  /** A match in a primary field needs no explanation. */
  primary?: boolean;
  /** Match complete field values instead of substrings. */
  exact?: boolean;
};

export type SearchMatch = { matched: boolean; reason: string | null };

/** Commas are OR; words inside one comma-separated group are AND. */
export function parseSearch(value: string): SearchGroup[] {
  return value
    .split(",")
    .map((group) => group.trim().toLowerCase().split(/\s+/).filter(Boolean))
    .filter((group) => group.length > 0);
}

export const searchTokens = (value: string): string[] => [...new Set(parseSearch(value).flat())];

const matchingValue = (field: SearchField, word: string) =>
  field.values.find((value) => (field.exact ? value.toLowerCase() === word : value.toLowerCase().includes(word)));

/** Matches one OR-group and explains every match that the primary field does not cover. */
function matchGroup(group: SearchGroup, fields: readonly SearchField[]): SearchMatch {
  const reasons: string[] = [];
  for (const word of group) {
    const primary = fields.find((field) => field.primary && matchingValue(field, word) !== undefined);
    if (primary) continue;
    let found = false;
    for (const field of fields) {
      const value = matchingValue(field, word);
      if (value === undefined) continue;
      found = true;
      const reason = `${field.label}: ${value}`;
      if (!reasons.includes(reason)) reasons.push(reason);
      break;
    }
    if (!found) return { matched: false, reason: null };
  }
  return { matched: true, reason: reasons.length > 0 ? reasons.join(" · ") : null };
}

export function matchSearch(value: string, fields: readonly SearchField[]): SearchMatch {
  const groups = parseSearch(value);
  if (groups.length === 0) return { matched: true, reason: null };
  for (const group of groups) {
    const result = matchGroup(group, fields);
    if (result.matched) return result;
  }
  return { matched: false, reason: null };
}
