# Contributing to HexDesk

Thanks for your interest in HexDesk. This document describes how work is
planned, developed, reviewed and released. Everything in the repository and on
GitHub — code, comments, commits, issues, pull requests and docs — is written
in English.

_Still figuring out what works, maybe some parts are overkill. But with AI better
safe then sorry_

## Setting up

Requirements (versions are pinned in the repository):

- Windows 10 or 11 (x64)
- Node.js 24 (see `.node-version`) and pnpm 11.25.0
- Rust 1.97.0 with the MSVC toolchain (see `rust-toolchain.toml`)
- The [Tauri 2 prerequisites](https://tauri.app/start/prerequisites/) for
  Windows
- Only to build an installer: `cargo install --locked cargo-about@0.9.3 --features cli`

```bash
pnpm install
pnpm --filter @hexdesk/frontend exec playwright install chromium
pnpm desktop:dev
```

`pnpm dev` runs only the frontend in a browser, which is quicker for UI work.

## Project layout

- `src/backend` — Rust crate and Tauri application.
- `src/frontend` — React + TypeScript UI (Vite, Vitest, Playwright).
- `.github/workflows` — CI checks and the release workflow.

## Backend crates and I/O

The backend is split into crates under `src/backend/crates`. Every crate is
one of three kinds:

- **Domain crates** hold data models, parsing, validation and rules, such as
  `hexdesk-blob`, `hexdesk-items`, `hexdesk-overlays` and `hexdesk-player`.
  They do no I/O. `hexdesk-model` holds the value types that several crates
  share, such as pictures, OCR text and HTTP requests and responses; every
  crate may depend on it.
- **Infrastructure crates** do the I/O: `hexdesk-net` (HTTP),
  `hexdesk-persist` (files and SQLite), `hexdesk-platform` (operating system
  and game process), `hexdesk-capture` (screen capture and OCR),
  `hexdesk-logging` and `hexdesk-diag`.
- **The application** in `src/backend` wires them together: Tauri commands,
  events, windows, the app lifecycle and credentials.

### Domain crates

- No dependency on `ureq`, Tauri, `rusqlite`, `windows` or `windows-sys`, or
  on an infrastructure crate, and no use of `std::fs`, `std::net`,
  `std::thread` or `std::process`.
- A domain crate does not send requests. It describes a request (URL,
  headers, body) and parses the response bytes it is given. When a source
  needs several requests, the next request is derived from the previous
  response.
- The current time is passed in by the caller. A domain crate never reads the
  clock, and gets paths, locale and other machine facts from its caller too.
- Errors are typed per crate.
- Tests use recorded responses and a fixed time, without network or disk.

### Network

- Every external request goes through `hexdesk-net`. It sets a timeout on
  every request and the HexDesk user agent, sends conditional requests with
  the stored ETag, retries with backoff, shares one response between
  identical requests in flight and keeps per-host rate limits.
- Long-lived connections, such as the warframe.market WebSocket, live in
  `hexdesk-net` as well; the domain crate builds and reads the messages.
- Credentials are passed in by the application for each request.
  `hexdesk-net` does not store them.

### Storage

- App data, caches and user data are written through `hexdesk-persist`,
  which replaces a file atomically. A replacement is written only after it
  has been validated, and an existing cache is never deleted before its
  replacement is ready.
- The SQLite database is opened with `hexdesk_persist::open_database`, which
  also runs the schema migrations. The queries stay with the code that owns
  the data.
- `hexdesk-logging`, `hexdesk-diag`, `hexdesk-platform` and
  `hexdesk-capture` handle their own files: logs, diagnostics exports, game
  files and OCR models. Development tooling and tests may use `std::fs`
  directly.

### Concurrency

- Network and file I/O are blocking calls. Work that can take long runs on
  worker threads, and every data pipeline has its own, so a slow source
  never delays another.
- Async Tauri commands hand blocking work to `spawn_blocking`. Tokio is used
  only where Tauri or a library requires it.
- A command that uses the network or can take long is async, because Tauri runs
  other commands on the thread that draws the window.

## Backend and frontend

Rules about the player's account and the game data live in a backend domain
crate, are tested there and leave a trace in the log. The frontend shows what
the backend worked out.

- **Backend facts:** ownership, what a recipe still needs, set completion,
  mastery and collection progress, prices and ducat values, relic values,
  counts that the player's data decides, game rules such as reset times and
  cycles, and anything that triggers a notification. The backend parses the
  source data, reconciles full and partial scans and sends typed facts
  through Tauri commands and events.
- **Backend runtime:** the application in `src/backend` owns credentials and
  sessions, requests with side effects, and work that follows the app
  lifecycle rather than a window, such as going invisible on start, on quit
  or after a timeout. Tokens stay in the backend; the frontend never receives
  or sends them.
- **Frontend:** filtering, searching, sorting and paging on the fields the
  backend sends, labels, formatting of numbers and times, countdowns to an
  instant the backend sent, layout, draft values in forms, and saved filter
  presets.
- A rule that more than one screen or overlay needs is written once, in the
  backend, and every screen reads its result.
- When a filter or label needs a fact about the account (owned, complete,
  mastered), the backend sends that fact as a field; the frontend only
  compares or shows it.
- A total about the account, such as owned items or completed parts in a
  tier, comes from the backend. A count of the rows the current search,
  filter or page shows is the frontend's.
- The backend validates submitted values, such as prices and riven stats,
  and decides how they are read. The frontend shows the result and may check
  a draft early to give feedback while typing.
- A rule that stays in the frontend on purpose says why in a comment next to
  it.

## Planning

- Work is tracked in GitHub issues. Every change starts with an issue; use the
  bug report or feature request template and assign the appropriate issue type.
- The milestone of an issue is the minor version it is planned for (`v2.1.0`,
  `v2.2.0`, …), also for a fix in a patch release. Work that is not planned yet
  has no milestone.
- Issues carry an `area:` label for the part of the app they touch.
- The [HexDesk Roadmap](https://github.com/users/OostHash/projects/2) project
  shows progress with the statuses Backlog, Ready, In progress and Done. Its
  Release Roadmap groups work by milestone; the Bug Tracker shows open
  issues with the Bug issue type.
- Versions are large minor releases (1.1, 1.2, …) without deadlines. A version
  is released when the planned work of its milestone is done.

## Branches

| Branch            | Purpose                                                               |
| ----------------- | --------------------------------------------------------------------- |
| `master`          | Released code only. Every commit here is a released version.          |
| `release/x.y`     | Development of the next minor version. One at a time.                 |
| `hotfix/x.y.z`    | Urgent patch on top of a release, branched from `master`.             |
| `feat/…`, `fix/…` | Short-lived topic branches for an issue or a group of related issues. |

- Topic branches start from the active `release/x.y` branch and are merged
  back into it through a pull request.
- A hotfix branches from `master`, is released, merged into `master`, and then
  `master` is merged into the active `release/x.y` branch so the fix is not
  lost.
- Name topic branches after the issue: `feat/12-collapsible-navigation`,
  `fix/31-stale-prices`.
- Related issues that build on each other may share one topic branch and one
  pull request that closes all of them (`Closes #1, #2, #3`). Name the branch
  after the shared topic, for example `feat/diagnostics`. Supporting work that
  the issues need does not get its own issue; describe it in the pull request.

## Commits

Use [Conventional Commits](https://www.conventionalcommits.org/) with a short,
lower-case, imperative subject:

```
fix: read prices from the HexDeskPricing mirror

Closes #31
```

Types in use: `feat`, `fix`, `refactor`, `test`, `docs`, `style`, `ci`,
`chore`. Keep each commit focused on one change.

## Pull requests

A feature or fix pull request targeting `release/x.y` names its issues with
`Closes #…` in the description and links them in GitHub's Development sidebar,
so the project workflows move linked work to In progress. The Close issues
workflow closes the named issues when the pull request merges, and gives an
issue without a milestone that of the release branch. Reopen an issue when
testing the release shows that it is not done. Confirm that the issue has the
correct milestone.

The final `release/x.y` pull request targeting `master` lists the delivered
issues without closing keywords (`Delivered: #165, #166`). They are closed
already, and a closing keyword would link them again and move them back to In
progress. A hotfix pull request targeting `master` uses `Closes #…`; its issues
get the milestone of the minor version it fixes when they have none.

Before opening a pull request:

- [ ] It names the relevant issue with `Closes #…` and targets the right branch.
      A release pull request to `master` lists the delivered issues without
      closing keywords.
- [ ] For code changes, `pnpm check` passes locally (format, lint, typecheck,
      all tests, `cargo fmt --check`, `cargo clippy`).
      Documentation-only pull requests retain the required CI checks but skip
      the heavy test suites.
- [ ] Behaviour changes have tests; UI changes were checked in the running
      app, with screenshots in the PR when the look changed.
- [ ] User-visible changes have an entry under `## [Unreleased]` in
      `CHANGELOG.md`.
- [ ] No secrets, tokens, logs with player names, or `.hexdesk-dev/` data are
      included.

Pull requests are merged by the maintainer once CI is green and the review is
done.

### CI report

Every job of the CI, dependency audit and dependency review workflows writes a
short report in its job summary: one line per step, whether it ran, and its
result, such as the number of tests or the advisories found. A job that skips
its checks because the pull request does not touch its part says so.

After each of these workflows finishes, the CI report workflow combines the
reports, and the status of CodeQL, into one comment on the pull request and
updates it on every push. The comment is the place to look first; the job
summaries and logs have the details.

The report scripts live in `.github/scripts/ci-report`. Test them with
`node --test ".github/scripts/ci-report/*.test.mjs"`, and preview the comment
for a commit without posting it:

```bash
GITHUB_TOKEN="$(gh auth token)" GITHUB_REPOSITORY=OostHash/HexDesk \
  HEAD_SHA=<commit> DRY_RUN=1 node .github/scripts/ci-report/pull-request.mjs
```

## Security

- Report vulnerabilities privately as described in `SECURITY.md`; never open a
  public issue for one.
- Dependency review checks every pull request for newly introduced advisories,
  and a daily audit scans the locked dependencies of the targets HexDesk
  ships (see `deny.toml` and `SECURITY.md`). Keep a pull request that
  changes dependencies focused on that change so the reports stay readable.
- Accept a known advisory only through a time-boxed entry in
  `.github/security/dependency-exceptions.txt`, and validate it with
  `bash .github/scripts/dependency-exceptions.sh check`.

## Code style

- Formatting is automatic: run `pnpm format` (Prettier and `cargo fmt`).
  Settings live in `.editorconfig`, the Prettier config and `rustfmt.toml`.
- ESLint must pass with no warnings ignored without a comment explaining why.
- Clippy runs with its default lints and `-D warnings`, so every warning fails
  the check. Allow a lint only on the item that needs it, with a comment
  explaining why.
- Do not add, remove or upgrade dependencies, or change the pinned toolchain,
  in an unrelated pull request.

### Comments

Comments are read by people who only have the code, so they describe the
code as it is, in this repository.

- Explain why: a rule, a constraint, a workaround or a choice that is not
  obvious. Do not restate what the code plainly does.
- Describe the present. History such as "used to", "the old version" or
  "replaces X" belongs in the commit message and the changelog.
- Only reference what a reader can open: paths in this repository, written
  from the root (`src/backend/src/runtime/market/client/mod.rs`), or public
  external sources that explain a rule. No private notes or documents.
- Issue numbers only for HexDesk issues (`#12`), and only when the comment
  needs the issue to make sense.
- Name other products only where the code is about them (warframe.market,
  WFCD, relics.run).
- No commented-out code, and no `TODO` or `FIXME` without an issue number.
- When code changes, update or remove the comments that describe it in the
  same change.

## Changelog

`CHANGELOG.md` follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and the project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
Write entries for users: what changed for them, not how the code changed.

## Releasing

Releases are made by the maintainer.

1. Make sure the planned work of the milestone is complete and the release
   branch is green.
2. Set the new version once in `[workspace.package]` in the root `Cargo.toml`.
   The backend crates inherit it, Tauri uses it for the app package and the
   frontend reads it from the running app.
3. In `CHANGELOG.md`, rename `## [Unreleased]` to `## [x.y.z] - YYYY-MM-DD`
   and add a fresh empty `## [Unreleased]` above it.
4. Open the release (or hotfix) pull request to `master` and merge it. A release
   lists every delivered issue without closing keywords, a hotfix closes its
   issues with `Closes #…`.
5. Tag the merge commit `vx.y.z` and push the tag. The release workflow checks
   that the tag matches the app version, runs `pnpm check`, and builds a signed
   draft release.
6. Review the draft release on GitHub and publish it. Close the milestone after a
   minor release.
7. Create the next `release/x.y` branch and its milestone, and give newly planned
   work that milestone.

## License

By contributing you agree that your contributions are licensed under the
project's license (see `LICENSE`).
