import { FILTER_CONCEPT_IDS, type FilterConceptId, type FilterPolarity } from "../lib/filterVocabulary";
export { FILTER_CONCEPTS, FILTER_CONCEPT_IDS, conceptLabel } from "../lib/filterVocabulary";
export type { FilterConcept, FilterConceptId, FilterPolarity } from "../lib/filterVocabulary";
export type ConceptSelection = readonly FilterPolarity[];
export type SharedFilters = Partial<Record<FilterConceptId, ConceptSelection>>;
export type SharedFacts = Partial<Record<FilterConceptId, boolean | null>>;

export const EMPTY_SHARED_FILTERS: SharedFilters = {};

export const conceptSelection = (filters: SharedFilters, id: FilterConceptId): ConceptSelection => filters[id] ?? [];

export const selectionFromBooleans = (positive: boolean, negative = false): ConceptSelection => [
  ...(positive ? (["positive"] as const) : []),
  ...(negative ? (["negative"] as const) : []),
];

export function toggleConcept(filters: SharedFilters, id: FilterConceptId, polarity: FilterPolarity): SharedFilters {
  const current = conceptSelection(filters, id);
  const next = current.includes(polarity) ? current.filter((value) => value !== polarity) : [...current, polarity];
  return { ...filters, [id]: next };
}

/** Both sides and neither side mean that the concept does not restrict the row. */
export function matchesConcept(selection: ConceptSelection, fact: boolean | null | undefined): boolean {
  if (selection.length !== 1) return true;
  if (fact === null || fact === undefined) return false;
  return selection[0] === "positive" ? fact : !fact;
}

export function matchesSharedFilters(filters: SharedFilters, facts: SharedFacts): boolean {
  return Object.entries(filters).every(([id, selected]) => matchesConcept(selected, facts[id as FilterConceptId]));
}

export const activeSharedFilterCount = (filters: SharedFilters, ids?: readonly FilterConceptId[]) =>
  (ids ?? FILTER_CONCEPT_IDS).reduce((count, id) => count + conceptSelection(filters, id).length, 0);
