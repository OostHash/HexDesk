#!/usr/bin/env node
//
// Closes the issues a merged pull request names with a closing keyword and
// gives the ones without a milestone that of the version they ship in. GitHub
// closes them itself only for merges into the default branch.
//
// Runs in the root of the merged code, whose Cargo.toml has the app's version.
//
// Input comes from the environment, set by the workflow:
//   GITHUB_TOKEN       token that may write issues
//   GITHUB_REPOSITORY  owner/name
//   GITHUB_API_URL     API base, set by the runner
//   PR_NUMBER          the merged pull request
//   PR_BODY            its description, untrusted text
//   BASE_REF           the branch it was merged into

import { appendFileSync, readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const REFERENCE = /#(\d{1,7})(?!\w)/g;
const CLOSING =
  /\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?):?\s+#\d{1,7}(?!\w)(?:\s*(?:,\s*and|,|and|&)\s*#\d{1,7}(?!\w))*/gi;

/** The issue numbers `body` names with a closing keyword, each once. Comments and code are not read. */
export function closingIssues(body) {
  const text = (body ?? "")
    .replace(/<!--[\s\S]*?(?:-->|$)/g, "")
    .replace(/^[ \t]*(```|~~~)[\s\S]*?(?:^[ \t]*\1|$(?![\s\S]))/gm, "")
    .replace(/`[^`\n]*`/g, "");
  const numbers = new Set();
  for (const [match] of text.matchAll(CLOSING)) {
    for (const [, number] of match.matchAll(REFERENCE)) {
      const issue = Number(number);
      if (issue > 0) numbers.add(issue);
    }
  }
  return [...numbers];
}

/** The app's version in the workspace `Cargo.toml`, or null. */
export function workspaceVersion(cargoToml) {
  const [, section] =
    /^\[workspace\.package\][ \t]*\r?\n([\s\S]*?)(?=^\[|$(?![\s\S]))/m.exec(
      cargoToml,
    ) ?? [];
  return /^version\s*=\s*"([^"]+)"/m.exec(section ?? "")?.[1] ?? null;
}

/**
 * The milestone of what is merged into `baseRef`: the version of a release
 * branch, else the minor version that `version` is a patch of. Null when
 * neither names one.
 */
export function milestoneTitle(baseRef, version) {
  const [, minor] =
    /^release\/(\d+\.\d+)$/.exec(baseRef ?? "") ??
    /^(\d+\.\d+)\.\d+$/.exec(version ?? "") ??
    [];
  return minor ? `v${minor}.0` : null;
}

/** The milestone called `title` as { number, title }, open or closed; null when there is none. */
export async function findMilestone(title, api) {
  if (title === null) return null;
  const { status, json } = await api(
    "GET",
    "/milestones?state=all&per_page=100",
  );
  if (status !== 200) throw new Error(`Milestones: HTTP ${status}`);
  const found = json.find((milestone) => milestone.title === title);
  return found ? { number: found.number, title } : null;
}

/**
 * Closes each of `numbers` with `api(method, path, body)`, which answers
 * { status, json }, and gives it `milestone` when it has none. Returns one
 * result per number: closed, skipped or failed, with the milestone it got.
 */
export async function closeIssues(numbers, api, milestone = null) {
  const results = [];
  for (const number of numbers) {
    const path = `/issues/${number}`;
    const issue = await api("GET", path);
    if (issue.status === 404 || issue.status === 410) {
      results.push({ number, outcome: "skipped", reason: "not found" });
    } else if (issue.status !== 200) {
      results.push({
        number,
        outcome: "failed",
        reason: `HTTP ${issue.status}`,
      });
    } else if (issue.json.pull_request) {
      results.push({ number, outcome: "skipped", reason: "a pull request" });
    } else {
      const open = issue.json.state === "open";
      const missing = milestone !== null && !issue.json.milestone;
      const changed =
        open || missing
          ? await api("PATCH", path, {
              ...(open ? { state: "closed", state_reason: "completed" } : {}),
              ...(missing ? { milestone: milestone.number } : {}),
            })
          : null;
      if (changed && changed.status !== 200) {
        results.push({
          number,
          outcome: "failed",
          reason: `HTTP ${changed.status}`,
        });
      } else {
        results.push({
          number,
          ...(open
            ? { outcome: "closed" }
            : { outcome: "skipped", reason: "already closed" }),
          ...(missing ? { milestone: milestone.title } : {}),
        });
      }
    }
  }
  return results;
}

/** The results as Markdown for the job summary. */
export function summary(pullRequest, results) {
  const lines = results.map(
    ({ number, outcome, reason, milestone }) =>
      `- #${number}: ${outcome}${reason ? ` (${reason})` : ""}${milestone ? `, milestone set to ${milestone}` : ""}`,
  );
  const list = lines.length > 0 ? lines : ["No closing keywords found."];
  return [`## Issues of #${pullRequest}`, "", ...list, ""].join("\n");
}

function githubApi({ GITHUB_API_URL, GITHUB_REPOSITORY, GITHUB_TOKEN }) {
  const base = `${GITHUB_API_URL ?? "https://api.github.com"}/repos/${GITHUB_REPOSITORY}`;
  return async (method, path, body) => {
    const response = await fetch(base + path, {
      method,
      redirect: "error",
      headers: {
        accept: "application/vnd.github+json",
        authorization: `Bearer ${GITHUB_TOKEN}`,
        "x-github-api-version": "2022-11-28",
      },
      ...(body ? { body: JSON.stringify(body) } : {}),
    });
    const json = response.status === 200 ? await response.json() : {};
    return { status: response.status, json };
  };
}

async function main(env) {
  const pullRequest = Number(env.PR_NUMBER);
  const numbers = closingIssues(env.PR_BODY);
  const api = githubApi(env);
  const title = milestoneTitle(
    env.BASE_REF,
    workspaceVersion(readFileSync("Cargo.toml", "utf8")),
  );
  const milestone = numbers.length > 0 ? await findMilestone(title, api) : null;
  const results = await closeIssues(numbers, api, milestone);
  const text = summary(pullRequest, results);
  console.log(text);
  if (numbers.length > 0 && milestone === null) {
    console.log(
      `::warning::No milestone ${title ?? "for this branch"}; issues without one were left as they are.`,
    );
  }
  if (env.GITHUB_STEP_SUMMARY) appendFileSync(env.GITHUB_STEP_SUMMARY, text);
  if (results.some(({ outcome }) => outcome === "failed")) process.exitCode = 1;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  await main(process.env);
}
