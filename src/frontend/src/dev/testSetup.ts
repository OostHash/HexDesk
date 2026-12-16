import { beforeEach } from "vitest";
import { resetFilterStores } from "../state/filterStore";
import { resetHistory } from "../state/history";

// Every test starts without the steps and filters of the one before it.
beforeEach(() => {
  resetHistory();
  resetFilterStores();
});
