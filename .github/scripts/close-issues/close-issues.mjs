#!/usr/bin/env node
//
// Closes the issues a merged pull request names with a closing keyword.
// GitHub does this itself only for merges into the default branch.
//
// Input comes from the environment, set by the workflow:
//   GITHUB_TOKEN       token that may write issues
//   GITHUB_REPOSITORY  owner/name
//   GITHUB_API_URL     API base, set by the runner
//   PR_NUMBER          the merged pull request
//   PR_BODY            its description, untrusted text

import { appendFileSync } from "node:fs";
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

/**
 * Closes each of `numbers` with `api(method, path, body)`, which answers
 * { status, json }. Returns one result per number: closed, skipped or failed.
 */
export async function closeIssues(numbers, api) {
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
    } else if (issue.json.state !== "open") {
      results.push({ number, outcome: "skipped", reason: "already closed" });
    } else {
      const closed = await api("PATCH", path, {
        state: "closed",
        state_reason: "completed",
      });
      results.push(
        closed.status === 200
          ? { number, outcome: "closed" }
          : { number, outcome: "failed", reason: `HTTP ${closed.status}` },
      );
    }
  }
  return results;
}

/** The results as Markdown for the job summary. */
export function summary(pullRequest, results) {
  const lines = results.map(
    ({ number, outcome, reason }) =>
      `- #${number}: ${outcome}${reason ? ` (${reason})` : ""}`,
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
  const results = await closeIssues(closingIssues(env.PR_BODY), githubApi(env));
  const text = summary(pullRequest, results);
  console.log(text);
  if (env.GITHUB_STEP_SUMMARY) appendFileSync(env.GITHUB_STEP_SUMMARY, text);
  if (results.some(({ outcome }) => outcome === "failed")) process.exitCode = 1;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  await main(process.env);
}
