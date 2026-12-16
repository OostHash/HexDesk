/**
 * Switches a page's sort along with its "Changed recently" filter: on lists
 * the latest change first, off returns to the sort from before. Another sort
 * chosen in the meantime stays.
 */
export function createRecentSort<S extends string>() {
  let before: S | null = null;
  return {
    on: (current: S | "recent"): "recent" => {
      if (current !== "recent") before = current;
      return "recent";
    },
    off: (current: S | "recent"): S | "recent" => {
      const sort = current === "recent" ? (before ?? current) : current;
      before = null;
      return sort;
    },
  };
}
