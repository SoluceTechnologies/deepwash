<div align="center">

# Deepwash

**Get your disk back. Keep your work.**

One fast, safe cleaner for developers, on Linux, macOS and Windows.

[![CI](https://github.com/SoluceTechnologies/deepwash/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/SoluceTechnologies/deepwash/actions/workflows/ci.yml) [![crates.io](https://img.shields.io/crates/v/deepwash)](https://crates.io/crates/deepwash) [![Licence](https://img.shields.io/badge/licence-AGPL--3.0-blue)](LICENSE)

[Install](#install) · [What it does](#what-it-does) · [Documentation](docs-public/README.md)

![The overview: how full the disk is, and what Clean, Docker, Purge and Installer could free](docs-public/pictures/overview.svg)

</div>

Old `node_modules`, forgotten containers, caches that nobody empties: a developer's disk fills up quietly. Deepwash finds it all in seconds, shows you exactly what would go, and removes only what you confirm.

## Install

| System | Command |
|---|---|
| macOS | `brew install solucetechnologies/deepwash/deepwash` |
| Debian, Ubuntu | [Add the apt repository](docs-public/install.md#debian-and-ubuntu), then `sudo apt install deepwash` |
| Windows, other Linux | [Download the latest release](https://github.com/SoluceTechnologies/deepwash/releases/latest) |
| With Rust | `cargo install --locked deepwash` |

Then type `deepwash`.

## What it does

| Command | What you get |
|---|---|
| **[Clean](docs-public/clean.md)** | Empties the caches of more than a hundred programs: browsers, package managers, editors, AI tools, the system |
| **[Docker](docs-public/docker.md)** | Removes stopped containers, unused images and old build cache, with Docker and Podman |
| **[Purge](docs-public/purge.md)** | Finds the build output of projects that you no longer touch: `node_modules`, `target`, `.venv`, `.next`… |
| **[Installer](docs-public/installer.md)** | Sends old `.dmg`, `.deb` and `.exe` installers to the Trash |
| **[Uninstall](docs-public/uninstall.md)** | Removes applications, and shows what they leave behind |
| **[Analyze](docs-public/analyze.md)** | Shows what fills a folder, and sends what you choose to the Trash |
| **[Status](docs-public/status.md)** | Processor, memory, disks, temperatures and battery, on one live page |
| **[Optimize](docs-public/optimize.md)** | Finds what quietly broke: failed services, dead startup entries, waiting updates |

![Analyze: the folders of a home with their share, size and age](docs-public/pictures/analyze.svg)

## Safe by design

- **You see it first.** Every item has its size, its age and the reason why it is selected or not.
- **You decide.** Nothing goes before you confirm it.
- **Your work is off limits.** Deepwash asks Git before it offers a folder, leaves alone what a running program uses, and refuses keys, passwords and system folders.
- **No guessing.** A cache is offered only when a documented rule knows it. What is not certain is never selected for you.
- **Private.** No account, no telemetry. It looks for a new version only when you type `deepwash update`.

![The review: exactly what will go, before the last question](docs-public/pictures/review.svg)

[Read every promise in detail](docs-public/safety.md)

## Fast

Written in Rust, in one 12 MB program without a runtime. On a 16-thread laptop, it measures 400,000 files in 0.14 s.

## Made for scripts too

```bash
deepwash purge                  # opens the interface
deepwash purge --json           # lists, as JSON
deepwash purge --apply --yes    # cleans without a question
```

[Options](docs-public/options.md) · [JSON and exit codes](docs-public/scripts.md) · [Settings](docs-public/settings.md)

## Coming from 1.x?

Version 2 is a complete rewrite. The commands changed: read the [migration guide](docs-public/migration-2.0.md) before you update a script.

## Help and licence

Something wrong? [Open an issue](https://github.com/SoluceTechnologies/deepwash/issues). Deepwash is free software under [AGPL-3.0-or-later](LICENSE), made by [Soluce Technologies](https://github.com/SoluceTechnologies).
