<p align="center">
  <picture>
    <source
      media="(prefers-color-scheme: dark)"
      srcset="assets/branding/hexdesk-logo-white.svg"
    >
    <source
      media="(prefers-color-scheme: light)"
      srcset="assets/branding/hexdesk-logo.svg"
    >
    <img
      src="assets/branding/hexdesk-logo.svg"
      width="132"
      alt="HexDesk emblem"
    >
  </picture>
</p>

<h1 align="center">HexDesk</h1>

<p align="center"><strong>The Origin System, Connected.</strong></p>

<p align="center">
  <a href="https://github.com/OostHash/HexDesk/actions/workflows/ci.yml"><img src="https://github.com/OostHash/HexDesk/actions/workflows/ci.yml/badge.svg?branch=master" alt="CI status"></a>
  <a href="https://github.com/OostHash/HexDesk/releases/latest"><img src="https://img.shields.io/github/v/release/OostHash/HexDesk?display_name=tag" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/OostHash/HexDesk" alt="License: GPLv3"></a>
  <a href="https://discord.gg/GTCrhPMPQY"><img src="https://img.shields.io/badge/Discord-join%20the%20community-5865F2?logo=discord&logoColor=white" alt="Discord"></a>
</p>

HexDesk is a free, open-source desktop companion for Warframe. It combines
inventory and mastery tracking, market tools, timers, relic overlays, and riven
analysis in one local app. Built by Tenno, for Tenno.

## Linux Support

HexDesk runs on Windows today. The next release focuses on Linux, and I want to
get it right instead of shipping something that only works on my machine.

Two kinds of help make the difference:

- **A Linux maintainer** who wants to help develop: platform-specific code,
  packaging, and the Linux build in CI.
- **Testers** on different distributions and setups: X11 and Wayland, NVIDIA
  and AMD, Warframe through Proton or native, with and without the OCR and
  overlay features.

You do not need to write code to be useful. Running a build, trying your usual
workflow, and reporting what breaks is exactly what this needs. I develop on
Windows, and while WSL, dual-boot and a VM get me part of the way, they cannot
cover the range of Linux setups this should support.

If you can help, reply in the
[Linux discussion](https://github.com/OostHash/HexDesk/discussions/22) or in
[#19](https://github.com/OostHash/HexDesk/issues/19), or say hello in the
[HexDesk Discord](https://discord.gg/GTCrhPMPQY). Even a few test runs are
welcome.

## Highlights

- **Inventory and Foundry** — track owned items, mastery, crafting requirements,
  Forma, relic drops, and favourites.
- **Market and Trading** — browse warframe.market prices, manage listings, copy
  whispers, and record completed trades.
- **Relics and Overlays** — compare relic value and show reward information
  in-game using Windows OCR.
- **Timers** — follow world cycles, resets, fissures, alerts, invasions, Baro,
  Nightwave, and other live events.
- **Rivens** — analyse rolls and compare stat quality.
- **Statistics** — review trade history, platinum activity, and inventory changes.

Most features work without an account. A warframe.market account is only needed
for listing and trading features.

## Safety and Privacy

HexDesk does not modify Warframe, inject code, or write to the game process.
The optional inventory scanner uses read-only process memory access and is
disabled until you enable it. Third-party tools are always used at your own risk.

App data is stored locally. HexDesk has no telemetry and sends no data to a
HexDesk server. Network access is used for public Warframe/community data,
warframe.market features, and update checks. Saved warframe.market credentials
are stored in Windows Credential Manager.

## Requirements

- Windows 10 or 11 (64-bit)
- Warframe installed for live inventory scanning
- A warframe.market account for optional trading features

## Installation

1. Download the latest Windows installer from [Releases](../../releases).
2. Run it. SmartScreen may warn for unsigned releases; choose
   **More info → Run anyway** only if you trust the download.
3. Launch HexDesk from the Start menu.

The installer places HexDesk in `C:\Program Files\HexDesk`, requests
administrator approval, and registers it with Windows so it can be removed
through **Installed apps**.

## Building From Source

Install Node.js 24+, pnpm, Rust, and the MSVC toolchain, then run:

```powershell
git clone https://github.com/OostHash/HexDesk.git
cd HexDesk
pnpm install
pnpm check
pnpm desktop:dev
```

## Project Status

HexDesk is an independent opinionated version of
[FrameForge 4.5.0](https://github.com/WyrmStudios/FrameForge). It uses its own
application identity and storage, so it can be installed alongside FrameForge.

Bug reports and feature requests are welcome through
[GitHub Issues](../../issues). You can also join the
[HexDesk Discord](https://discord.gg/GTCrhPMPQY) to talk with other players and
try new builds.

## Credits and Data Sources

HexDesk exists because the Warframe community keeps its data and tools
available. Thank you to everyone below, and to the players who report bugs,
test builds and suggest improvements.

- **[FrameForge](https://github.com/WyrmStudios/FrameForge)** by Sikewyrm —
  the project HexDesk is derived from.
- **[WFCD](https://github.com/WFCD)** — the Warframe Community Developers keep
  [warframe-items](https://github.com/WFCD/warframe-items),
  [warframe-drop-data](https://github.com/WFCD/warframe-drop-data) and
  [warframe-worldstate-data](https://github.com/WFCD/warframe-worldstate-data),
  which provide the item catalogue, drop tables, names and node data.
- **[warframe-public-export-plus](https://github.com/calamity-inc/warframe-public-export-plus)**
  by Calamity Inc — recipes, resources, the name table, vendor data,
  challenges and reward tables from Digital Extremes' Public Export.
- **[browse.wf](https://browse.wf)** by Calamity Inc — the current bounties of
  the Zariman, Cavia and the Hex, the Steel Path Incursions of each day and the
  arbitration of each hour.
- **[warframe.market](https://warframe.market)** by 42bytes — the item
  catalogue, orders, prices, player status and the API and WebSocket
  [documentation](https://docs.warframe.market).
- **[relics.run](https://relics.run)** — price history, mirrored by
  [HexDeskPricing](https://github.com/OostHash/HexDeskPricing) for the daily
  bulk prices.
- **[Warframe Wiki](https://wiki.warframe.com)** — relic, void and reward data.
- **[warframestat.us](https://warframestat.us)** — item images served from
  `cdn.warframestat.us`.
- **[Digital Extremes](https://www.warframe.com)** — Warframe itself, the
  Public Export files and the game assets.
- **[Steam](https://store.steampowered.com)** — the news feed shown with the
  world state.
- **[ocrs](https://github.com/robertknight/ocrs)** by Robert Knight — the
  open-source OCR engine and models used as the fallback when Windows OCR is
  not available.
- **The community Riven database** — by 44bananas the
  [spreadsheet](https://docs.google.com/spreadsheets/d/1zbaeJBuBn44cbVKzJins_E3hTDpnmvOk8heYN-G8yy8)
  behind the riven analyzer.

## License

HexDesk is licensed under [GPLv3](LICENSE). It is derived from FrameForge
4.5.0, with a rewritten frontend. See [NOTICE](NOTICE) for the copyright and
authorship details.

HexDesk is not affiliated with Digital Extremes Ltd. Warframe is a trademark
of Digital Extremes Ltd.
