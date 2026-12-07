import { ArrowLeftRight, CheckCheck, Clock3, Hammer, Lock, PackageCheck, Sparkles, Star, type LucideIcon } from "lucide-react";

export const FILTER_CONCEPT_IDS = ["owned", "complete", "vaulted", "prime", "mastered", "tradeable", "building", "recent"] as const;
export type FilterConceptId = (typeof FILTER_CONCEPT_IDS)[number];
export type FilterPolarity = "positive" | "negative";

type VocabularyTone = "neutral" | "accent" | "info" | "success" | "warning" | "danger";

export type FilterConcept = {
  id: FilterConceptId;
  label: string;
  oppositeLabel: string;
  icon: LucideIcon;
  tone: VocabularyTone;
  control: "pair" | "toggle";
};

/** Labels and presentation shared by filters, badges and saved filter layouts. */
export const FILTER_CONCEPTS: Readonly<Record<FilterConceptId, FilterConcept>> = {
  owned: { id: "owned", label: "Owned", oppositeLabel: "Not owned", icon: PackageCheck, tone: "success", control: "pair" },
  complete: { id: "complete", label: "Complete", oppositeLabel: "Incomplete", icon: CheckCheck, tone: "success", control: "pair" },
  vaulted: { id: "vaulted", label: "Vaulted", oppositeLabel: "Unvaulted", icon: Lock, tone: "danger", control: "pair" },
  prime: { id: "prime", label: "Prime", oppositeLabel: "Non-Prime", icon: Sparkles, tone: "accent", control: "pair" },
  mastered: { id: "mastered", label: "Mastered", oppositeLabel: "Unmastered", icon: Star, tone: "accent", control: "pair" },
  tradeable: { id: "tradeable", label: "Tradeable", oppositeLabel: "Not tradeable", icon: ArrowLeftRight, tone: "info", control: "pair" },
  building: { id: "building", label: "Building", oppositeLabel: "Not building", icon: Hammer, tone: "info", control: "pair" },
  recent: { id: "recent", label: "Changed recently", oppositeLabel: "Unchanged", icon: Clock3, tone: "info", control: "toggle" },
};

export const conceptLabel = (id: FilterConceptId, polarity: FilterPolarity = "positive") =>
  polarity === "positive" ? FILTER_CONCEPTS[id].label : FILTER_CONCEPTS[id].oppositeLabel;
