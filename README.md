# Deepwash

Deepwash frees disk space on a developer's computer. It finds four things that grow without anybody noticing:

- the caches of browsers, package managers and other applications;
- what Docker and Podman leave behind: stopped containers, unused images, old build cache;
- the build output of your projects: `node_modules`, `target`, `.venv`, `build` and similar folders;
- old installers in your downloads.

It also [uninstalls applications](#applications) with what they leave behind, shows [where the space of a folder goes](#where-the-space-goes), whatever is in it, and [how the computer is doing](#the-state-of-the-computer), and checks [what this computer needs](#what-this-computer-needs).

It shows what it found, how much space each item takes and how old it is, and removes only what you confirm. It works in an interactive terminal interface or from scripts, on Linux, macOS and Windows.

![The overview: a disk that is 76 % full, the total that could be freed, and a line for Clean, Docker, Purge and Installer, each with the space that could be freed and the part that is selected](docs-public/pictures/overview.svg)

> [!IMPORTANT]
> This page describes **2.0, which is in beta**. Homebrew, apt and crates.io still install 1.4, whose commands do something else: there, `deepwash docker` removes every container at once, running ones included, without a preview. Check with `deepwash --version`. If you come from 1.x, read the [migration guide](docs-public/migration-2.0.md).

**Contents:** [What it never does](#what-it-never-does) · [Install](#install) · [First use](#first-use) · [Caches](#caches) · [Containers](#containers) · [Projects](#projects) · [Old installers](#old-installers) · [Applications](#applications) · [Where the space goes](#where-the-space-goes) · [The state of the computer](#the-state-of-the-computer) · [What this computer needs](#what-this-computer-needs) · [Touch ID for sudo](#touch-id-for-sudo) · [Options](#options) · [Scripts](#scripts) · [Settings](#settings) · [Files and uninstalling](#files-and-uninstalling) · [The beta](#the-beta)

## What it never does

Deepwash deletes files, and **what `clean`, `docker` and `purge` remove is gone for good: they do not use the Trash**. The other commands work in another way:

- [`deepwash installer`](#old-installers) moves old installers to the Trash, unless you add `--permanent`.
- [`deepwash uninstall`](#applications) lets the program that installed an application remove it, which is for good on Linux and Windows. On macOS the application goes to the Trash. What an application leaves behind always goes there.
- [`deepwash analyze`](#where-the-space-goes) moves what you choose to the Trash, and never removes anything for good.
- [`deepwash optimize`](#what-this-computer-needs) frees nothing. One of its tasks lets a program write its own files again, and delete those that are out of date.

These rules hold everywhere, and some of them name the commands that they are about:

- Nothing is removed until you ask for it. The interface shows a review and asks for a confirmation. The text commands only list, until you add `--apply`: then they show the list and ask in a terminal. In a script, `--apply` is your agreement.
- `clean`, `docker`, `purge` and `installer` offer something only when it is known what it is: a folder by the files beside or inside it, an installer by its name and its content. A folder that holds files tracked by Git, or that is a repository itself, is refused. In `analyze`, you choose yourself, also a whole repository.
- Build output is selected only in a project that you have not changed for 7 days: see [What is selected](#what-is-selected). What may be the only copy of your work is never selected for you.
- System folders, SSH, GPG and AWS keys, password stores, the profiles of the usual browsers, except the folders in them that hold only a cache, and the storage of container engines are refused, whatever you ask.
- A cache of the system, such as the packages that apt keeps, goes only through the command of the program that owns it. The two exceptions are single entries of `/Library/Caches` on macOS and of `C:\Windows\Temp`, which Deepwash removes itself. Deepwash shows the whole command, never selects one that needs the administrator, and leaves the password to `sudo`.
- A cache is offered only when a rule inside Deepwash names its folder, with the page or the observation that the rule comes from.
- What a running program uses is left alone: `purge` leaves the build output of a project in which a program works, `clean` the cache of a program that its rule names, `installer` an AppImage, and `uninstall` an application. `analyze` checks something else: what you selected stays when a program stands in it or was started from it. A file that a program only has open is not seen. `purge` and `analyze` see the programs of your own account only.
- Inside the folders that it searches, it does not follow links, and does not enter another disk or a mounted folder. It names the mounted folders that it left out: give one to `deepwash purge` to search it.
- Running containers, named images and volumes are never selected for you. The one command that takes them all asks you to type the name of the engine.
- Each item is checked again right before it goes. When another folder took its place, or when a check refuses it, it stays, and Deepwash says why. In `clean` and `purge`, **a folder that you selected yourself goes with what it holds at that moment**, also files written after you saw the list. So does what an application leaves behind, in `uninstall`, but to the Trash. In `analyze` and `installer`, an item stays when anything in it changed. There is one exception in `purge`: it stays when it now holds something that may be saved nowhere else and that the list did not show, such as a Git repository, changed packages, or files that Git no longer ignores.
- An application goes only when you choose it, and what it leaves behind, such as its settings and its data, only when you choose that too. **A snap and an application of the Microsoft Store are different: snap and Windows delete their data with them, whatever you choose**, and the list says so before. What its package manager says that it would remove with it is shown first, and the question is asked again right before the removal: another answer stops it. Two things cannot be shown before: Flatpak may also remove runtimes that are out of support, and a hook, a plugin or a script of a package manager may do more than it says. With apt, DNF, Zypper and pacman, Deepwash compares the installed packages afterwards, and names what else went. What the system needs cannot be chosen.
- What cannot be read stays. What is not certain is never selected for you.
- It sends nothing anywhere. It uses the network only for a container engine that you name yourself, and for `deepwash update`, which asks GitHub for the newest version when you type it. A command of another program does what that program does.

A selected item can still be something that you wanted to keep, such as the packages of a project that you use without a network. Read the list before you confirm.

## Install

### Archives

Take the archive of your system from the [releases page](https://github.com/SoluceTechnologies/deepwash/releases). There is one for Linux, macOS and Windows, each for `x86_64` (Intel, AMD) and `arm64` (Apple silicon, ARM).

On Linux and macOS:

```bash
version=2.0.0-beta.1
system=linux     # or macos
machine=x86_64   # or arm64
name=deepwash-$version-$system-$machine
page=https://github.com/SoluceTechnologies/deepwash/releases/download/$version

curl -fLO "$page/$name.tar.gz" -fLO "$page/SHA256SUMS"
shasum -a 256 --check --ignore-missing SHA256SUMS
```

The last command must answer `OK`. If your system has no `shasum`, use `sha256sum` without `-a 256`. Then:

```bash
tar -xzf "$name.tar.gz"
mkdir -p ~/.local/bin
cp "$name/deepwash" ~/.local/bin/
~/.local/bin/deepwash --version
```

`~/.local/bin` has to be in your `PATH` for `deepwash` to work alone. The programs are not signed with a paid certificate: macOS blocks one that was downloaded with a browser, until you allow it in the privacy and security settings. One downloaded with `curl` starts at once.

On Windows, in PowerShell:

```powershell
$name = "deepwash-2.0.0-beta.1-windows-x86_64"   # or arm64
$page = "https://github.com/SoluceTechnologies/deepwash/releases/download/2.0.0-beta.1"

Invoke-WebRequest "$page/$name.zip" -OutFile "$name.zip"
Invoke-WebRequest "$page/SHA256SUMS" -OutFile SHA256SUMS
(Select-String -SimpleMatch "$name.zip" SHA256SUMS).Line.Split(" ")[0] -eq (Get-FileHash "$name.zip").Hash
```

The last command must answer `True`. Then:

```powershell
Expand-Archive "$name.zip" -DestinationPath .
& ".\$name\deepwash.exe" --version
```

Move `deepwash.exe` to a folder of your `PATH`.

Each archive also holds the licence, the licences of the libraries that the program contains (`THIRD-PARTY-LICENCES.txt` and `RUST-LICENCES.html`), this page and the completion scripts.

To check that an archive was really built by this repository, use the [GitHub program](https://cli.github.com): `gh attestation verify "$name.tar.gz" --repo SoluceTechnologies/deepwash`.

### From source

You need [Rust](https://www.rust-lang.org/tools/install) 1.90 or newer and a C compiler.

```bash
cargo install --locked --git https://github.com/SoluceTechnologies/deepwash --tag 2.0.0-beta.1 deepwash
```

### The stable version

1.4 stays available with Homebrew, apt and `cargo install deepwash`: see [DISTRIBUTION.md](DISTRIBUTION.md). Its documentation is on the [branch `main`](https://github.com/SoluceTechnologies/deepwash/tree/main).

### New versions

```bash
deepwash update
```

It says which version is installed and where it came from, whether a new one exists, and how to get it: `sudo apt-get update && sudo apt-get install --only-upgrade deepwash`, `brew upgrade deepwash`, `cargo install`, or the page with the archives. **It changes nothing and never replaces the program**, because a package manager may upgrade more than Deepwash.

- No other command asks, and neither does the interface. Deepwash never looks for a new version by itself.
- GitHub sees the address of your network and the word `deepwash`, nothing else. The question goes through the `curl` of your system, and `HTTPS_PROXY`, `ALL_PROXY` and `NO_PROXY` are honoured.
- The page of a version can be there before its archives. While it holds only source code, the version is not ready, so wait.
- A beta is told only when you run a beta, and with its page only: no package manager has it.
- Without an answer, it says why, and the exit code is 4. In a script, read `update.is_newer` with `--json`.

### Completion

Each archive has a folder `completions` for bash, zsh, fish, PowerShell and elvish. The program prints them too:

```bash
mkdir -p ~/.local/share/bash-completion/completions ~/.config/fish/completions
deepwash completion bash > ~/.local/share/bash-completion/completions/deepwash
deepwash completion fish > ~/.config/fish/completions/deepwash.fish
```

## First use

Type `deepwash`. It looks at the caches of your account, at the container engines of this computer, at your projects and at old installers, and shows how full your disk is, what each could free, and a total. Installers go to the Trash, so they are not part of the total. Nothing goes from this page.

To uninstall an application, press `6`: applications are not part of these totals, because nobody can rebuild them.

1. Choose Clean, Docker, Purge or Installer with the arrows, then press `Enter`.
2. Look through the list. `[x]` goes, `[ ]` stays, `[-]` cannot be removed. The lower part of the page says why.
3. Select or unselect with `Space`, then press `Enter` to see the review: exactly what goes, and nothing else. When you selected something that Deepwash had left unselected, the review repeats why.
4. Press `Enter` again for the last question, and answer it.

![The review: three folders of two projects, 2.2 GB, under the title "Will be removed permanently"](docs-public/pictures/review.svg)

If you would rather see text first, this only lists and removes nothing:

```bash
deepwash purge --no-tui
```

### Keys

| Key | What it does |
|---|---|
| Arrows, `j`, `k`, mouse | Move |
| `Space` | Select or unselect |
| `a`, `n` | Select everything shown, except what may exist nowhere else; unselect everything shown |
| `→` or `l` | All details of an item |
| `Enter` | Go on: open, review, confirm |
| `Esc` | One page back |
| `/` | Show only the names that hold a text |
| `s`, `g` | Change the order; group containers by Compose project |
| `K` | Add a folder to the keep list, so that no run removes it |
| `r`, `m` | Scan again; read the messages of the scan |
| `Tab`, `1` to `9`, `0` | Go to another page; `0` opens the last one |
| `?`, `q` | Help; quit |

Analyze has keys of its own, and no keep list, no "select everything" and no groups: see [Where the space goes](#where-the-space-goes).

During a removal, `Esc` or Ctrl-C stops after the items being removed. A second Ctrl-C leaves at once.

An item marked `slow to rebuild` can be downloaded or built again, but it is large or may come back in another version. A container marked `loses its files` goes with the files written inside it, and the settings of a network marked `loses settings` may be saved nowhere else. An item marked `may be unique` may exist nowhere else, or not come back the same, and the mark is red when it may be the only copy, such as a volume, or a folder with a Git repository deep inside: `a` never selects it, and removing it asks for the key `y`.

## Caches

```bash
deepwash clean
deepwash clean --min-size 100M
```

`clean` lists the folders that programs fill with copies of what they can download or make again, one line for each folder, by application. It looks only at places that it knows, and never searches for folders that look like a cache.

- **Selected**: a cache that its program makes again by itself, in the same version, such as the one of a browser or of npm.
- **Only listed**: what needs a large download, such as the browsers of a test tool, or what may hold something of yours: the local Maven repository, the browsers of Playwright, the R packages of renv, the models of Ollama, LM Studio, Jan, llama.cpp and PyTorch. The list says why. A cache outside your home, where one of your variables such as `XDG_CACHE_HOME` or `npm_config_cache` leads, is only listed too.
- **Not available**: the cache of a program that runs. Close the program, then try again. When the running programs cannot be listed, nothing is selected. The folder of pre-commit is left alone while it holds changes that were set aside, and the one of Playwright while it holds a browser profile.
- **Never touched**: cookies, passwords, sessions, history, bookmarks, extensions and settings, also when they stand beside a cache. Your documents and downloads. A link in the place of a cache, and what it leads to.

Good to know:

- **A file that you put into a cache folder yourself goes with it.** Nothing tells it from the rest, so look at the path in the list, and give a folder that you use to the [keep list](#settings).
- **The next start of a program can be slower**, and it may need the network: what was in its cache comes back little by little.
- **On macOS**, the folders of some applications can only be read when your terminal has Full Disk Access. Deepwash does not ask for it: it lists what it could not look at and says where to allow it.
- **A cache that one of your variables moved**, such as `GOPATH` or `CARGO_HOME`, is not offered, because other files of yours may stand there. npm is the exception.
- **`deepwash clean` also lists your Trash.** It is never selected for you, and emptying it cannot be undone. When something was added or taken out since the list was shown, it is left alone. On macOS this needs Full Disk Access for your terminal. On Windows, only the Recycle Bin of the disk that holds your home is emptied.
- `sudo deepwash clean` is refused, because the caches are those of your own account.

What it knows today:

- **Developer tools**: npm, pnpm, Yarn, Bun, Deno, Corepack, node-gyp, nvm, Electron, Prisma, Playwright, Puppeteer, Cypress, pip, uv, Poetry, pyenv, pre-commit, Cargo, rustup, Go, golangci-lint, sccache, ccache, Zig, Bazel, vcpkg, Arduino, Gradle, Maven, Coursier, Android Studio, CocoaPods, Xcode, Dart and Flutter packages, Expo, Bundler, RubyGems, rbenv, Composer, NuGet, Hex, opam, Cabal, Stack, CPAN, Julia, renv, JetBrains (logs), Visual Studio, Visual Studio Code, VSCodium, Zed, Sublime Text, Homebrew (downloads), mise, GitHub CLI, act, kubectl, Helm, Terraform and OpenTofu, minikube, Lima, Vagrant, Trivy, SonarScanner, Azure CLI and Google Cloud CLI (logs).
- **AI tools**: the models of Hugging Face, Ollama, LM Studio, Jan, llama.cpp and PyTorch, the cache of OpenCode, and the logs of OpenCode, Claude Code, Codex and GitHub Copilot CLI.
- **Browsers**: Chrome, Chromium, Brave, Edge, Vivaldi, Firefox, LibreWolf and GNOME Web, while they are closed. Not Safari, Opera nor Arc.
- **Applications and games**: Slack, Discord, Teams, Telegram, Thunderbird, Obsidian, Spotify, OBS (logs), Blender, darktable, Kdenlive, Unity, Godot, Steam (shaders) and Minecraft (logs).
- **The system**: thumbnails, shaders of Mesa and NVIDIA, the copies of yay and paru, and on Windows reports of crashes and temporary files.

Songs kept for offline use, the files of Telegram, the messages in the cache of Thunderbird, the chat in the logs of Minecraft and the temporary files of Windows may be unique, so they are never selected for you. `deepwash rules` gives the whole list for your system.

`clean` also names large cache folders that it does not know, and a few that another program must remove: the AI model of Chrome, the previous version of Windows, core dumps. It never removes them.

### Commands of other programs

Some caches must be cleaned by the program that owns them: apt, DNF 5, Zypper, pacman, apk, the system journal, Snap, Flatpak, rpm-ostree, Nix, uv, pnpm and the component store of Windows. `clean` lists the command instead of a folder, when the program is installed and its folder exists.

- The list and the review show the whole command, and the other folders that it may change, and so does the question of the command line. What you read is what runs.
- None of them is selected by default, and the list says why. Some need the rights of the administrator. For others the program decides what goes, and Deepwash cannot show it before.
- On Linux and macOS, Deepwash asks for the rights after you confirmed: `sudo` asks for your password, once. Without the password these commands are skipped, each with the line to run yourself, and the rest goes on. If your `sudo` allows only one of these commands without a password, Deepwash cannot test that and skips it. On Windows, open the terminal as administrator first.
- A command is never cut in the middle. Ctrl-C waits for its end, and the next ones do not start. When you leave at once with a second Ctrl-C, or close the terminal, the command goes on by itself, and the last message names it.
- The space that it freed is measured in its folder, before and after.
- A command stays when its folder, or one of the others that it may change, is in your keep list, is excluded, or leads to a protected folder, and when another folder is mounted there.
- A cache of the system is emptied at its usual place only. When you moved it behind a link, or when another account can change a folder on the way, Deepwash leaves it to you.
- In a session of root, only the commands for the administrator are offered. The caches of uv, pnpm, Flatpak and Nix are cleaned from your own account, and those in the home of root stay.
- An old revision of a Snap goes with the data that the program kept for that revision, for every account of the computer. Such a row is marked `may be unique`. It may give its space back later only, because Snap keeps the last downloads in its own cache.
- Nix gets your `NIX_CONFIG`, `NIX_USER_CONF_FILES` and `XDG_CONFIG_HOME`. Deepwash shows their names, never their values.
- Of the system journal, only archived files of this computer that are older than 14 days go.
- On Windows, `pnpm` and `uv` are found only as an `.exe` in `PATH`, not as a `.cmd`. DISM gets the temporary folder of your session (`TEMP` and `TMP`). Microsoft does not document whether it uses it. If it does, a program that runs in your account might be able to change files that DISM uses there.
- On macOS, Deepwash can remove old entries of `/Library/Caches` that belong to root, with `sudo`. It must itself be installed in a folder that only root can change: a copy from Homebrew or `cargo install` is refused there, with the reason.
- On Windows, in a terminal opened as administrator, it lists the files directly in `C:\Windows\Temp` that belong to the system and did not change for 7 days. Folders there are left alone.
- Not tried yet on a real computer: the commands of rpm-ostree and of the Flatpak programs of the whole system, and a cleaning of the component store of Windows that Deepwash started.
- Deepwash looks at the usual folder of each program. A cache that you moved with a variable is not listed here. When a program is installed but its folder of the system is missing, `clean` says so.
- What applications left behind that are gone is not listed here, but by [`deepwash uninstall`](#applications).

`deepwash rules` lists the caches that Deepwash knows on your system, and `deepwash rules explain ID` says for one of them which folders it looks at or which command it runs on each system, what keeps it from being selected, which program must be closed, and where this knowledge comes from. Neither looks at your files.

## Containers

```bash
deepwash docker
```

![The list of containers, images, networks, volumes and build cache of a Docker engine, with the unused ones selected](docs-public/pictures/containers.svg)

This works with Docker 23 or newer and with Podman. It talks to the engine itself, and removes objects one by one.

| Object | Selected? | Why |
|---|---|---|
| Container stopped for 7 days or more | Yes | It is probably forgotten. **The files written inside it are lost**, so their size is shown. Its volumes stay |
| Container stopped more recently, or never started | No | You may start it again |
| Image without a name that nothing uses | Yes | This is what a new build or a new pull leaves behind. Docker may also count an image that you pulled by its digest as one. Podman 4 does not say enough about them, so there they stay unselected |
| Image with a name | No | Pulling or building it again may not give the same content |
| Build cache unused for 7 days or more | Yes | The next build makes it again. Podman does not tell its build cache, so it is never listed |
| Newer build cache | No | The next builds need it |
| Volume | No | It may hold data that exists nowhere else, such as a database |
| Unused network | No | It takes no space |
| Running container, and all that it uses | Not available | Only `--all` takes it |

Good to know:

- **Looking can start an engine.** On some systems, systemd holds the socket of Docker or Podman and starts the engine as soon as somebody asks, as with any `docker` command. Deepwash never starts one itself.
- **On macOS and Windows**, the engine keeps its data in one large file, which may not shrink when objects go. Deepwash says so and names the next step.
- **Engines on another computer** are refused, even when `DOCKER_HOST` or your Docker context points to one. To use one, name it with `--context NAME` or `--host ADDRESS`. `tcp://127.0.0.1` counts as another computer. `ssh://` works from Linux and macOS.
- **If your account may not use the engine**, `sudo deepwash docker` works. Its history is then the one of the administrator: `sudo deepwash history`. `sudo deepwash purge` is refused, because your projects do not need it.

To empty one engine completely, running containers and volumes included:

```bash
deepwash docker --all           # shows everything that would go
deepwash docker --all --apply   # asks for the name of the engine
```

## Projects

```bash
deepwash purge
deepwash purge ~/work --older-than 30
```

Without a path, `purge` searches the folders of your home that hold projects, such as `Projects`, `Code`, `dev` or `src`. Set `purge_paths` in the [settings](#settings) to choose them yourself. One that is on a network, or given by another program such as an encrypted folder, is named and not searched: give its path, or add it to `purge_paths`.

| Ecosystem | Folders |
|---|---|
| JavaScript | `node_modules`, `.next`, `.nuxt`, `.output`, `.turbo`, `.parcel-cache`, `.svelte-kit`, `.astro`, `.angular`, `.expo` |
| Rust, Maven | `target` |
| Gradle | `build`, `.gradle`, `.cxx` |
| Python | `.venv`, `venv`, `.tox`, `.nox`, `__pycache__`, `.pytest_cache`, `.mypy_cache`, `.ruff_cache` |
| .NET | `bin`, `obj` |
| PHP, Dart, Zig | `vendor`, `.dart_tool`, `.zig-cache`, `zig-out` |
| Swift and Xcode | `.build`, `DerivedData`, `Pods` |
| Terraform, Terragrunt | `.terraform`, `.terragrunt-cache` |
| Elixir, Erlang, OCaml, Haskell | `_build`, `deps`, `.stack-work`, `dist-newstyle` |
| Any project | `dist`, `build`, `coverage`, and folders with a valid `CACHEDIR.TAG` |

A name alone is never enough: `target` counts only beside a `Cargo.toml` or a `pom.xml`, for example. To add names of your own, use `--name`.

Projects below system folders, such as `/usr/src/app` or `/var/www`, are refused.

### What is selected

An item is selected when it can be rebuilt at little cost, and when nothing changed for 7 days, neither inside the folder nor in its project.

- **The project** is the whole Git repository. When you change one file of `frontend/`, the build output of `backend/` in the same repository is not selected either. Without Git, the project is the outermost folder with a project file. Your home folder never counts as one, even when it is a repository.
- **A change** is a visible file with a recent date. A new clone and a `git pull` count, because they date files today. Hidden files and folders, `*.log`, `*.tsbuildinfo` and the build output itself do not. Deepwash does not notice that a file was deleted. When a part of the project cannot be read, nothing in it is selected.
- **Only what it searches counts.** With `deepwash purge PATH`, it does not look at the rest of the repository.
- **Using a project is not a change.** Deepwash cannot see that you run a project every day without changing it, so its old build output can be selected.
- **The age in the list** is the one of the newest file inside the folder, not of the project. The packages of a project that you changed this morning can show 90 days.

### What may be the only copy

Some folders look like build output but may hold work that is saved nowhere. They are never selected for you, and are marked `may be unique`, so look inside first:

- a folder that Git neither tracks nor ignores;
- `dist`, `build`, `coverage` or a name of yours, in a project without a Git repository. In a repository, they are offered only when Git ignores them;
- a folder with a repository deeper inside;
- the build output of a project kept with Subversion, Mercurial, Jujutsu, Sapling, Bazaar, Darcs, Fossil, CVS, Plastic SCM, Perforce or a local workspace of Team Foundation, because Deepwash asks only Git which files belong to a project. Perforce is seen by its file `.p4config`, when there is one;
- a Python environment that holds something of yours, such as `venv/src` or `venv/main.py`;
- packages that you changed after the installation, or that it did not install;
- a folder of which a part cannot be read. This one is not removed at all.

The list gives the reason for every item that is not selected. Packages without a lock file stay unselected too, because other versions may come back. Deepwash asks `git` about each project that is in a repository: without that program, these projects are listed, but not removed.

### Programs that are running

Deepwash does not remove build output while a program works in its project, not even when you select it yourself. Here the project is only the folder that the list shows above the item, not the whole repository. Small programs count too: from within a project, `deepwash purge . | less` finds `less` there. Leave the folder first, or close the program.

**It sees only the programs of your own account.** The system does not tell where the others work. So a project that a web server or a container of Docker uses, and that nobody changed for 7 days, looks like any other quiet project: put it in the keep list, or unselect it.

## Old installers

```bash
deepwash installer
deepwash installer --permanent
```

`installer` lists the installers that came at least 14 days ago, in your download folder and on your desktop: `.dmg`, `.pkg`, `.msi`, `.exe`, `.deb`, `.rpm`, `.AppImage`, `.iso` and the like, and an archive that holds nothing else but a readme or a licence. It looks inside each file, so a program that only ends in `.exe` is not one.

- It selects nothing by itself. A disk image (`.dmg`, `.iso`) may be one that you made, and an AppImage may be the program that you use: both are marked `may be unique`. What you select goes to the Trash, and its space is free when you empty the Trash.
- `--permanent` removes it at once. On Windows this is the only way, because Windows may destroy a file that it announced for the Recycle Bin.
- An item on another disk than your Trash is left alone, without `--permanent`.
- An AppImage that one of your own launchers starts, or that runs, is left alone. So is a file that is only in the cloud.
- A download folder on a server is named, and not searched: it may not answer.

## Applications

```bash
deepwash uninstall
deepwash uninstall vlc --no-tui   # what would go, and why, without removing it
deepwash uninstall vlc --apply
```

`uninstall` lists your applications with their source and their size, and with the date of their last use on macOS. Below each one stands what it would leave behind. Nothing is selected for you, and `a` selects nothing here.

![Uninstall: applications with their size and source, what one of them leaves behind below it, and two that cannot be uninstalled with their reason](docs-public/pictures/uninstall.svg)

- The package manager, or the uninstaller that belongs to the application, removes it. Deepwash shows the command, everything that goes with it, and what stays. Settings in `/etc`, and packages that only this application needed, stay.
- A name can be the one of the application, of its package, or its identifier. When it fits several applications, they are listed and nothing is removed.
- What an application leaves behind is known by the whole identifier of the application, never by a name that looks alike. It goes only with its application, only once that one is gone, and always to the Trash. In scripts, give its full path to `--select`.
- The last group, "Left behind by applications that are gone", holds what applications left that you uninstalled before. It is never selected for you: a command line tool, or an application on another disk, may still use it. Name it by its identifier, such as `deepwash uninstall org.example.Paint`. What changed in the last 30 days stays, and when the list of applications is not complete, a note says so instead. On Windows it is only listed.
- An application that runs cannot be uninstalled: close it first. Deepwash ends no program. On macOS, it stops the background services of a bundle before it moves it.
- Data is chosen together with the cache inside it, because one folder holds both.
- The result names what is still there and why, also files that appeared while the uninstaller worked. A package manager that says "done" while the application stays counts as failed.

| | What can be uninstalled | What is only listed, with the reason |
|---|---|---|
| Linux | Applications of apt, DNF 5, Zypper, pacman, Snap and Flatpak | DNF 4, AppImages and everything on a system made from an image. A snap with files in `/var/snap` |
| macOS | Applications in `/Applications` and `~/Applications` that belong to you. They go to the Trash | Casks of Homebrew, parts of macOS, and applications with a system extension or of another account |
| Windows | Applications with an uninstaller in the registry, and the ones of the Microsoft Store | Uninstallers that are not a plain program with a full path. From a terminal of the administrator, everything of the registry |

Good to know:

- On Linux, a package manager asks for your password through `sudo`, which Deepwash never sees. Do not start `uninstall` itself with `sudo`.
- `snap` and the Microsoft Store delete the data of an application with it. Snap keeps a copy for about 30 days, Windows keeps none. The list says so before.
- On Windows, the window of the uninstaller opens and asks there. Deepwash waits until it has ended, and cannot know what it deletes. Without a terminal, such an application is refused. Nothing goes to the Trash there, so files that an application leaves in your folders are not offered.
- An application that its own installer put somewhere, such as in `/opt`, is not listed on Linux: no package manager knows it.
- Leftovers are found for Flatpak and for applications of macOS, the ones of snaps go with the snap. A package of Linux does not say where its program writes, so nothing is offered for it.
- On macOS, allow Full Disk Access for your terminal to see the data of applications from the App Store, in `~/Library/Containers`. Without it, Deepwash does not look there, so that macOS does not ask you in the middle of a scan, and names the folder.
- The first list can take many seconds on a slow disk. It then says what it waits for.

## Where the space goes

```bash
deepwash analyze
deepwash analyze ~/Videos
```

Without a path, it reads your home folder. The largest folders and files come first, and the sizes grow while it reads. **Nothing is removed for good here**: what you select can be moved to the Trash, and its space is free once you empty the Trash. As text or JSON, `analyze` only looks.

![Analyze: the folders of a home with their share, size and age, and one of them selected for the Trash](docs-public/pictures/analyze.svg)

| Key | What it does |
|---|---|
| `Enter`, `→`, click | Open the folder |
| `Esc`, `←` | Go back to the folder around |
| `Space` | Select or unselect. Deepwash first checks whether it may go to the Trash, and says why when it may not. The title adds up the sizes |
| `d`, Delete | Review what is selected, then move it to the Trash. The last question is answered with `y` only |
| `n` | Unselect everything, also in the other folders |
| `m` | More about it: why it is special, and its whole path |
| `t`, `o` | The 200 largest files of every folder; the largest ones that did not change for a year |
| `/`, `s` | Show only the names that hold a text; sort by size, name or age |
| `v` | Show it in the file manager. Not from a distant terminal, without a display, or as the administrator |
| `c` | Give its path to the clipboard of the terminal. Some terminals refuse that, so the path is shown too |
| `r` | Read every folder again |

Good to know:

- Nothing can be selected while the folders are read. `[+]` stands inside a folder that is selected. What changes is no longer selected, and is named.
- What is selected is read once more right before it goes to the Trash. It stays when anything in it changed since you saw it, when a program runs in it, or when it holds a Git repository with files that Git neither tracks nor ignores, or with changes that are not committed. So do the folders directly in your home, such as `~/Documents`, and what you keep.
- `in Purge`, `in Clean` or `in Installer` beside a name means that this list offers it too, and its details name the key that opens it. It is the better place for what can be built again. This needs a scan by that tool, which the overview starts.
- Opening a file with some programs changes its details, and that counts as a change: press `r`, and select it again.
- A folder that holds a bare Git repository cannot be selected, because nobody can say what still uses it. The stores of some package managers hold such repositories: empty them with the program that owns them.
- With a Git repository go its commits that were never pushed, its stashes and the files that Git ignores, such as `.env`. A program counts as running in a folder only when it stands in it or was started from it: one that only has a file open there is not seen.
- Until you empty the Trash, your file manager can put back what went there.
- Nothing can be selected on Windows, because the Recycle Bin may destroy a large file, nor with `sudo`. The page says so at its top. On Linux and macOS, what is on another disk than your Trash stays too: use the file manager for it.
- A size is the space taken on the disk. `≥` means that it is at least this much: a part is still being read, or cannot be read.
- Another disk or a network folder inside the folder is named, and not counted. Give its path to look at it.
- A file with several names counts once, in the first folder that was read. So these sizes say where the space is, not what a removal would free.

## The state of the computer

```bash
deepwash status
```

The page shows the processor, memory, disks, network, graphics card, temperatures, fans, battery and the programs that use the most, and is renewed each second. **It only looks: no program is stopped and nothing is changed.** `→` shows everything that was read, and why something is not available.

![Status: processor, memory, disks, network, sensors, battery and programs of a laptop, with a score of 100](docs-public/pictures/status.svg)

The score starts at 100, and every point that it loses has its reason beside it:

| What costs points | Points |
|---|---|
| A disk of 10 GB or more has less than 10 % free, less than 5 %, or less than 1 GB. Only the worst disk counts | 10, 25, 40 |
| Less than 15 % of the memory is available, or less than 5 % | 10, 25 |
| More than half of the swap is used while memory is short | 10 |
| The processor is more than 90 % busy in three samples in a row | 10 |
| A sensor is above its own limit | 25 |
| The battery holds less than 80 % of its first capacity, or less than 60 % | 5, 10 |

What could not be checked costs nothing, and is named beside the score. Good to know:

- macOS and Windows do not tell everything here. Windows gives no temperatures, fans, load average or swap use, and macOS no fans. Graphics cards and the activity of the disks are read on Linux only, and few cards tell their use.
- The sensors of Linux have names in plain words where the documentation of their drivers allows it. `→` shows their own names too. The "cooling value" of an AMD processor steers its fans, and is no real temperature.
- A disk on a server is named, and never asked: it may not answer.
- The share of a program is the one of the whole processor, all cores together.

## What this computer needs

```bash
deepwash optimize
```

This page checks a few things that go wrong on many computers without a word, and says what it found. Every check only looks. Nothing here frees space, and nothing here promises more speed.

![Optimize: a task that is useful now and selected, one that is only useful when a site does not open, and a report about two services that failed](docs-public/pictures/optimize.svg)

**Deepwash can do a few tasks itself.** Each one shows why it is useful, what it does and the whole command. It is selected only when a check found that it is needed, and never when it needs an administrator. Nothing is done before you confirm.

| Task | System | Offered |
|---|---|---|
| Renew the list of file types, and the list of apps for file types | Linux | When something in your home is missing from the list |
| Forget stored addresses of web sites | All, on Linux with `systemd-resolved` only | Always, never selected: nothing tells whether it is needed. It helps when a site opens the wrong page since its address changed. On macOS it asks for your password |

**Everything else is a report.** It has no box, because only you can decide, and it names a command that shows more: services that failed, programs to start at login that are gone, packages that nothing needs any more, new settings beside yours after an update, commands whose file is gone, a drive that is never told which space is free, settings files that cannot be read, drives that Windows has not optimised for weeks, and updates that wait for a restart.

- "fine" means that the check found nothing. "not known" means that it could not tell, never that something is wrong.
- A check that gets no answer ends after 10 seconds, and the others do not wait for it.
- **The program that renews the list of file types also deletes and replaces files**: the `.xml` files below `~/.local/share/mime`, outside its folder `packages`. Deepwash starts it only when that program made every one of them. With one that you made, the task is not available, and names it.
- The file types are looked for in `~/.local/share` only, also when `XDG_DATA_HOME` leads elsewhere.
- On Linux, services and the drive are checked with systemd. Another weekly task for the drive, as with `cron`, is not seen.

## Touch ID for sudo

```bash
deepwash touchid
```

On macOS 14 or newer, `sudo` can ask for your fingerprint before your password, when one line of `/etc/pam.d/sudo_local` is active. This command says whether it is, and lists the steps to switch it yourself. **It only looks: nothing is changed**, because one wrong line in that file stops `sudo` for everybody. On other systems, it ends with the exit code 4.

- The steps begin with a root shell in a second terminal. Keep it open until `sudo` has accepted you in the first one.
- It warns when `/etc/pam.d/sudo` holds rules that Apple did not write, such as a second factor, because an accepted finger skips them. It also warns when an organisation manages these files.
- **The password is still asked** over ssh and everywhere else outside the session of the desktop, because [the module of Apple](https://github.com/apple-oss-distributions/pam_modules/blob/main/modules/pam_tid/pam_tid.c) checks that. Terminal multiplexers leave that session, [as the authors of another module explain](https://github.com/fabianishere/pam_reattach).

## Options

| Command | What it does |
|---|---|
| `deepwash` | Overview of what each tool could free |
| `deepwash clean` | Caches of your applications and developer tools |
| `deepwash docker` | Containers, images, networks, volumes and build cache |
| `deepwash purge [PATH]` | Build output of projects |
| `deepwash installer` | Old installers in your download folder and on your desktop, moved to the Trash |
| `deepwash uninstall [NAME...]` | Your applications, and what they leave behind |
| `deepwash analyze [PATH]` | Where the space of a folder goes |
| `deepwash status` | State of the computer, with a score and its reasons |
| `deepwash optimize` | What this computer needs, and the tasks that Deepwash can do |
| `deepwash history` | What the previous runs removed |
| `deepwash rules`, `deepwash rules explain ID` | The caches that `clean` knows, and why |
| `deepwash touchid` | Whether `sudo` asks for Touch ID on macOS, and how to switch it yourself |
| `deepwash config` | Settings in use, and what is wrong with them |
| `deepwash completion SHELL` | Completion script of a shell |
| `deepwash update` | Whether a new version exists, and how to get it |
| `deepwash remove` | Remove Deepwash itself, with its settings and its history |

| For `clean`, `docker`, `purge`, `installer` and `uninstall` | What it does |
|---|---|
| `--apply` | Remove the selected items, or move them to the Trash with `installer`. In a terminal, it asks first. `optimize` takes it too, to do the selected tasks, and so does `remove`, with `--yes` and `--dry-run` |
| `--yes`, `-y` | Do not ask. Only with `--apply` |
| `--dry-run` | Only show, even with `--apply` |
| `--select ID,...` | Select these items too. What is selected without it goes as well |
| `--exclude ID,...` | Never remove these items. Wins over everything |
| `--min-size SIZE` | Leave out what is smaller, such as `500M` or `1G`. Not with `uninstall` |
| `--older-than DAYS` | Leave out what was used more recently. With `docker`, this hides images, volumes and networks, whose last use is not known. Not with `uninstall` |
| `--no-journal` | Go on when the history cannot be written, for example on a full disk |

The identifier of a folder is its full path. The one of a container object is the last line below it in the text list, and the one of a command is the line below it that starts with `owner:`.

| Only for one command | What it does |
|---|---|
| `docker --context NAME`, `docker --host ADDRESS` | Use this engine. An address starts with `unix://`, `npipe://`, `tcp://` or `ssh://` |
| `docker --stopped-older-than DAYS` | Select containers stopped for this long |
| `docker --cache-older-than DAYS` | Select build cache unused for this long |
| `docker --all` | Select everything that one engine holds |
| `docker --confirm NAME` | Name of the engine that `--all --apply` empties, for scripts |
| `purge --name NAME` | Also offer folders with this name. In a repository, only those that Git ignores |
| `installer --permanent` | Remove the selected installers for good instead of moving them to the Trash. On Windows, this is the only way |
| `analyze --depth LEVELS` | Levels of folders to list as text or JSON, from 1 to 20. In a terminal, it prints text |
| `status --watch` | Go on, with one answer after each interval, until Ctrl-C |
| `status --interval SECONDS` | Time between two samples, from 1 to 3600 |
| `remove --keep-settings` | Leave the settings, for a later installation |

| Everywhere | What it does |
|---|---|
| `--json` | Print one JSON document |
| `--no-tui` | Print text instead of opening the interface |
| `--no-color` | No colours. `NO_COLOR` is honoured too |
| `--debug` | Details about the run on standard error |
| `--help`, `--version` | Help and version |

## Scripts

> [!WARNING]
> In a terminal, `deepwash`, `deepwash clean`, `deepwash docker`, `deepwash purge`, `deepwash installer`, `deepwash uninstall`, `deepwash analyze`, `deepwash status` and `deepwash optimize` **open the interface**, also with a path or a filter such as `--older-than`. A script that calls one of them and that somebody starts by hand waits there for a key. In scripts, always give `--json`, `--no-tui` or `--apply --yes`.

> [!WARNING]
> Only a terminal can be asked. **Where there is none, such as in a scheduled task, `--apply` removes without a question**, with or without `--yes`. Run the same command without `--apply` first.

```bash
deepwash clean --apply --yes
deepwash docker --apply --yes
deepwash purge ~/Projects --older-than 30 --apply --yes
deepwash purge --json | jq '.totals.ticked_size.bytes'
```

Emptying an engine from a script needs its name, as the list shows it:

```bash
deepwash docker --all --apply --confirm default
```

`--json` prints one document on standard output, also after an error. It has a `schema_version`, the `items` with their `id`, `size`, `risk` and `ticked`, what was `skipped`, the `totals` and the `errors`. `incomplete` is `true` when something may be missing from the list, for example a folder that could not be read. `last_changed` is the date of the newest file of a folder, `last_used` the one that an engine gives for an object. `ticked` means selected, and `risk` is `safe`, `costly` or `data`, which the interface shows in words. An item of `clean` also has its `rule`, its `family` and the `method` of its removal, or the `command` that cleans it as a list of words, which `deepwash rules --json` explains. Sizes are in bytes and say how certain they are: `exact`, `at_least`, `estimated` or `unknown`. Dates are seconds since 1970. Messages go to standard error.

An item of `deepwash optimize` has its `kind` (`task` or `report`), its `need` (`needed`, `unknown`, `on_request` or `not_needed`), the `answer` of the check with what it `found`, `why` it is useful, what it `changes`, and for a report `shows_more`, the command that shows more. Reports are in `skipped`, and so are the tasks that are not needed, and those that are needed but cannot run, for example without the rights of the administrator: `reason` says why.

`deepwash analyze --json` has a `tree` instead of a list of items. Each folder has its `size`, its number of `files`, the date of its `newest` file and its `state`: `read`, `partly_read`, `unreadable`, `mounted`, `network`, or `not_read` when it was made after the walk. `folders` and `files_listed` hold what is directly inside, and are `null` below the last level, which `--depth` chooses. `largest` and `old` hold 200 files each at most. `complete` is `false` when a part could not be read.

```bash
deepwash analyze ~/Videos --depth 2 --json | jq '.tree.folders[] | {path, size: .size.bytes}'
```

`deepwash status --json` takes two samples, one interval apart, because rates need two. It gives the `health` with its `score`, `reasons` and what was `not_checked`, then every value. A value that is not known is `null`, and `missing` says why. With `--watch`, each line is one document:

```bash
deepwash status --watch --interval 10 --json | jq -c '{at, score: .health.score}'
```

| Exit code | Meaning |
|---|---|
| 0 | Done, or nothing to do |
| 1 | Some items could not be removed |
| 2 | The command is not written correctly |
| 3 | Refused for safety, for example because the settings cannot be read |
| 4 | Something is not available here, such as the container engine, Touch ID outside macOS, or an answer about the newest version |
| 130 | Cancelled with Ctrl-C |

## Settings

The file is optional. `deepwash config` says where it is and which values are in use.

```toml
keep = ["~/Projects/thesis"]
purge_paths = ["~/Projects", "~/work"]
recent_days = 14
stopped_days = 30
cache_days = 7
threads = 4
theme = "dark"
reduced_motion = true
```

| Key | Meaning | Default |
|---|---|---|
| `keep` | Folders that are never removed, nor anything inside them. `K` in the interface adds one | none |
| `purge_paths` | Folders that `purge` searches | found in your home |
| `recent_days` | Build output is not selected when it, or its [project](#what-is-selected), changed in this number of days | 7 |
| `stopped_days` | A container stopped for this long is selected | 7 |
| `cache_days` | Build cache unused for this long is selected | 7 |
| `threads` | Number of threads that read the disk | one per core |
| `theme` | `auto`, `dark` or `light`. A terminal with 16 colours shows few of them with `light` | `auto` |
| `reduced_motion` | No animation | `false` |

On Windows, write paths between single quotes: `'C:\Users\Zoe\Projects'`. When the file cannot be read, or holds a key that Deepwash does not know, nothing is removed until it is corrected: a misspelled `keep` would protect nothing. The lists still work, and name the key.

## Files and uninstalling

| | Linux | macOS | Windows |
|---|---|---|---|
| Settings | `~/.config/deepwash` | `~/.config/deepwash` | `%APPDATA%\deepwash` |
| History | `~/.local/state/deepwash` | `~/Library/Logs/deepwash` | `%LOCALAPPDATA%\deepwash\log` |
| Last totals | `~/.cache/deepwash` | `~/Library/Caches/deepwash` | `%LOCALAPPDATA%\deepwash\cache` |

On Linux, `XDG_CONFIG_HOME`, `XDG_STATE_HOME` and `XDG_CACHE_HOME` are honoured.

- The history has a line before and after each removal, so an interrupted run can be seen. It is in `journal.jsonl`, and the oldest part goes when it grows over about 50 MB. On Linux and macOS, only you can read it. A run that only lists does not write it.
- The last totals are what the overview shows while it scans. Only the overview keeps them. Every removal drops the one of its tool, and one that moves something to the Trash drops them all.

### Removing Deepwash

```bash
deepwash remove           # names every file, and removes nothing
deepwash remove --apply   # asks first
```

This takes the totals of the last scan, the program, the settings and the history, and nothing else. `--keep-settings` leaves the settings.

- **The settings and the history go only when the program is really gone.** A Deepwash that stays needs them: without your keep list, the next run could remove a folder that you keep. So they stay when the program cannot be removed, when you stop the run before, and when a file `deepwash` is found somewhere else, in your `PATH` or in the usual folders. It may be another copy, which a scheduled task starts. Version 1.x does not know `remove` and does not need these files. The preview and the result then say what to do, in this order: first the program, then the folders.
- **Before you start**, close every other Deepwash and stop the scheduled ones. A copy under another name is not seen. The settings are those of this home folder: when other computers or containers use the same one, they lose their keep list too.
- **The program goes the way it came.** A package of apt goes through `dpkg`, which asks for the rights of the administrator and removes it for every account of the computer. One of Cargo goes through `cargo uninstall`. With Homebrew, the command is shown and you run it, because `brew uninstall` may also remove other formulas that nothing needs any more. A file that you copied yourself is removed by Deepwash, unless it stands in a folder of the system or is in your keep list.
- **On Windows**, a program that runs cannot be removed. Delete `deepwash.exe` yourself when the command has ended, and then the two folders that it names.
- **When a package manager fails**, run the command again first. Nothing of yours was lost: the settings and the history are still there.
- **What is left for you gives the exit code 0 too**, because everything that Deepwash could do is done. In a script, read `own_removal.program.removed` with `--json`.
- A file that Deepwash did not write stays, also in its own folders, and is named. So does a folder of Deepwash that a link leads to, with all it holds, the real file behind a link, and what is in your keep list.
- The files of the apt repository are named and stay, with the command that removes them. So do the history and the lock of `sudo deepwash docker`, which are in the home of the administrator.
- While another run removes something, nothing goes. With settings that cannot be read, nothing goes either, because the keep list is not known: correct or delete the file first.
- A completion script that you made yourself stays.

## The beta

2.0 is a new program, not a newer 1.4. Beta means that the safety rules and the tests are in place, that the options and the JSON document may still change before 2.0.0, and that more people have to use it on more computers.

- Tested by machines on Linux, macOS and Windows, and on Linux with Docker 23 and 29 and Podman 4 and 5. Not used yet by people on macOS and Windows, nor tried with Docker Desktop or Podman machines.
- No person has used `deepwash uninstall` yet: try it first on an application that you can install again.
- A server that does not answer any more can hold up `clean`, `docker`, `purge`, `installer`, `uninstall` and the selection in `analyze`, because Deepwash first looks at the folders that it must never remove. On Linux this happens when a link in your home, or a folder in `keep`, leads to a folder *inside* the server, such as `~/Music` to `/mnt/nas/Music`. On macOS and Windows, a server mounted directly in your home is enough. Deepwash then says what it waits for: connect the server, or unmount it.
- A folder in `keep` that the system mounts only when it is needed is known by its path alone until then. Deepwash does not recognise it under another name, such as the same folder on a second mount.

The [release notes](docs-public/release-notes/2.0.0-beta.1.md) list the known limits and say how to go back to 1.4.

**Something went wrong, or was selected and should not have been?** Open an [issue](https://github.com/SoluceTechnologies/deepwash/issues). Give the version, your system, the command and what it printed. `--no-tui --debug` prints more. The output holds the names of your folders, so read it before you post it.

## Licence

`AGPL-3.0-or-later`, see [LICENSE](LICENSE). Versions up to 1.4.0 remain under the MIT licence.

Copyright (C) 2026 Charles Gauthereau / Soluce Technologies
