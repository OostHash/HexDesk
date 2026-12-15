import { beforeEach } from "vitest";
import { resetHistory } from "../state/history";

// Every test starts without the steps of the one before it.
beforeEach(resetHistory);
