# Clean: caches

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

- **A file that you put into a cache folder yourself goes with it.** Nothing tells it from the rest, so look at the path in the list, and give a folder that you use to the [keep list](settings.md).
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

## Commands of other programs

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
- What applications left behind that are gone is not listed here, but by [`deepwash uninstall`](uninstall.md).

`deepwash rules` lists the caches that Deepwash knows on your system, and `deepwash rules explain ID` says for one of them which folders it looks at or which command it runs on each system, what keeps it from being selected, which program must be closed, and where this knowledge comes from. Neither looks at your files.
