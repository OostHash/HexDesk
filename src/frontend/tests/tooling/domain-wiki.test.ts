import { describe, expect, it } from "vitest";
import { wikiUrl } from "../../src/domain/wiki.ts";

const searched = (name: string) => new URL(wikiUrl(name)).searchParams.get("search");

describe("wiki links", () => {
  it("looks a relic up without its refinement", () => {
    for (const refinement of ["Intact", "Exceptional", "Flawless", "Radiant", "Relic"]) {
      expect(searched(`Meso Y2 ${refinement}`)).toBe("Meso Y2");
    }
    expect(searched("Axi A12 Radiant")).toBe("Axi A12");
    expect(searched("Requiem IV Intact")).toBe("Requiem IV");
  });

  it("leaves every other name as it is", () => {
    for (const name of ["Soma Prime", "Requiem Eterna Relic", "Ack & Brunt"]) expect(searched(name)).toBe(name);
  });
});
