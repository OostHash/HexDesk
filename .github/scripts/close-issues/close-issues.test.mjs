import assert from "node:assert/strict";
import { test } from "node:test";
import {
  closeIssues,
  closingIssues,
  findMilestone,
  milestoneTitle,
  summary,
  workspaceVersion,
} from "./close-issues.mjs";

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

test("takes the milestone from the release branch, else from the version", () => {
  assert.equal(milestoneTitle("release/2.2", "2.1.1"), "v2.2.0");
  assert.equal(milestoneTitle("master", "2.1.1"), "v2.1.0");
  assert.equal(milestoneTitle("master", "2.10.0"), "v2.10.0");
  assert.equal(milestoneTitle("master", null), null);
  assert.equal(milestoneTitle(undefined, "2.x"), null);
});

test("reads the version of the workspace only", () => {
  const manifest = [
    "[workspace]",
    'members = ["a"]',
    "",
    "[workspace.package]",
    'version = "2.1.1"',
    "",
    "[profile.dev]",
    'version = "9.9.9"',
  ].join("\n");
  assert.equal(workspaceVersion(manifest), "2.1.1");
  assert.equal(workspaceVersion(manifest.replaceAll("\n", "\r\n")), "2.1.1");
  assert.equal(
    workspaceVersion('[workspace.package]\nversion = "3.0.0"'),
    "3.0.0",
  );
  assert.equal(workspaceVersion('[package]\nversion = "1.0.0"'), null);
});

test("finds a milestone by its title, also a closed one", async () => {
  const list = [
    { number: 6, title: "v2.1.0", state: "closed" },
    { number: 7, title: "v2.2.0", state: "open" },
  ];
  const api = async () => ({ status: 200, json: list });
  assert.deepEqual(await findMilestone("v2.1.0", api), {
    number: 6,
    title: "v2.1.0",
  });
  assert.equal(await findMilestone("v3.0.0", api), null);
  assert.equal(await findMilestone(null, api), null);
  await assert.rejects(
    findMilestone("v2.1.0", async () => ({ status: 500, json: {} })),
  );
});

test("sets a missing milestone, also on a closed issue, and keeps another one", async () => {
  const { api, calls } = fakeApi({
    1: { state: "open", milestone: null },
    2: { state: "closed", milestone: null },
    3: { state: "open", milestone: { number: 4 } },
    4: { state: "closed", milestone: { number: 4 } },
    5: { state: "open", milestone: null, pull_request: {} },
  });
  const milestone = { number: 7, title: "v2.2.0" };
  assert.deepEqual(await closeIssues([1, 2, 3, 4, 5], api, milestone), [
    { number: 1, outcome: "closed", milestone: "v2.2.0" },
    {
      number: 2,
      outcome: "skipped",
      reason: "already closed",
      milestone: "v2.2.0",
    },
    { number: 3, outcome: "closed" },
    { number: 4, outcome: "skipped", reason: "already closed" },
    { number: 5, outcome: "skipped", reason: "a pull request" },
  ]);
  assert.deepEqual(
    calls.filter(({ method }) => method === "PATCH").map(({ body }) => body),
    [
      { state: "closed", state_reason: "completed", milestone: 7 },
      { milestone: 7 },
      { state: "closed", state_reason: "completed" },
    ],
  );
});

test("summarises what happened", () => {
  assert.equal(
    summary(7, [
      { number: 1, outcome: "closed" },
      {
        number: 2,
        outcome: "skipped",
        reason: "already closed",
        milestone: "v2.1.0",
      },
    ]),
    "## Issues of #7\n\n- #1: closed\n- #2: skipped (already closed), milestone set to v2.1.0\n",
  );
  assert.equal(
    summary(7, []),
    "## Issues of #7\n\nNo closing keywords found.\n",
  );
});
