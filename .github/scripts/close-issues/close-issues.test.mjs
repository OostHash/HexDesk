import assert from "node:assert/strict";
import { test } from "node:test";
import { closeIssues, closingIssues, summary } from "./close-issues.mjs";

test("reads every closing keyword and list of numbers", () => {
  assert.deepEqual(closingIssues("Closes #12"), [12]);
  assert.deepEqual(closingIssues("closes #1, #2, and #3 & #4"), [1, 2, 3, 4]);
  assert.deepEqual(
    closingIssues("Fixes: #5\nresolved #6\nFIX #7\nclosed #8"),
    [5, 6, 7, 8],
  );
  assert.deepEqual(closingIssues("Closes #9\n\nCloses #9"), [9]);
});

test("reads no other mention", () => {
  for (const body of [
    "",
    null,
    undefined,
    "Part of #158",
    "Delivered: #165, #166",
    "encloses #1",
    "Closes owner/repo#1",
    "Closes 12",
    "Closes #12a",
    "Closes #123456789",
    "Closes #0",
  ]) {
    assert.deepEqual(closingIssues(body), [], String(body));
  }
});

test("stops at the end of a list", () => {
  assert.deepEqual(closingIssues("Closes #1. Part of #2"), [1]);
  assert.deepEqual(closingIssues("Closes #1\nPart of #2"), [1]);
});

test("skips comments and code", () => {
  const body = [
    "<!-- Closes #1 -->",
    "`Closes #2`",
    "```",
    "Closes #3",
    "```",
    "Closes #4",
    "<!-- open comment",
    "Closes #5",
  ].join("\n");
  assert.deepEqual(closingIssues(body), [4]);
  assert.deepEqual(closingIssues("```\nCloses #1"), []);
});

/** An API over `issues`, with the calls it got. */
function fakeApi(issues, patchStatus = 200) {
  const calls = [];
  const api = async (method, path, body) => {
    calls.push({ method, path, body });
    if (method === "PATCH") return { status: patchStatus, json: {} };
    const issue = issues[path.split("/").pop()];
    return issue ? { status: 200, json: issue } : { status: 404, json: {} };
  };
  return { api, calls };
}

test("closes open issues and skips everything else", async () => {
  const { api, calls } = fakeApi({
    1: { state: "open" },
    2: { state: "closed" },
    3: { state: "open", pull_request: {} },
  });
  assert.deepEqual(await closeIssues([1, 2, 3, 4], api), [
    { number: 1, outcome: "closed" },
    { number: 2, outcome: "skipped", reason: "already closed" },
    { number: 3, outcome: "skipped", reason: "a pull request" },
    { number: 4, outcome: "skipped", reason: "not found" },
  ]);
  assert.deepEqual(
    calls.filter(({ method }) => method === "PATCH"),
    [
      {
        method: "PATCH",
        path: "/issues/1",
        body: { state: "closed", state_reason: "completed" },
      },
    ],
  );
});

test("reports a failed close and goes on", async () => {
  const { api } = fakeApi(
    { 1: { state: "open" }, 2: { state: "closed" } },
    403,
  );
  assert.deepEqual(await closeIssues([1, 2], api), [
    { number: 1, outcome: "failed", reason: "HTTP 403" },
    { number: 2, outcome: "skipped", reason: "already closed" },
  ]);
});

test("summarises what happened", () => {
  assert.equal(
    summary(7, [
      { number: 1, outcome: "closed" },
      { number: 2, outcome: "skipped", reason: "already closed" },
    ]),
    "## Issues of #7\n\n- #1: closed\n- #2: skipped (already closed)\n",
  );
  assert.equal(
    summary(7, []),
    "## Issues of #7\n\nNo closing keywords found.\n",
  );
});
