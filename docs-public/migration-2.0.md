# From 1.x to 2.0

2.0 is a new program with the same name. No command of 1.x removes anything any more as it was written. `deepwash docker` without options only lists, and so does `deepwash clean`, which now looks at the caches of your account and no longer at projects. Every other old form is refused: Deepwash removes nothing, prints the new form and gives exit code 2. So a forgotten scheduled task never cleans something else.

## Before you update

1. Look for `deepwash` in your scripts, scheduled tasks and aliases.
2. Replace each form with the table below, first **without** `--apply`, and read the list that it prints.
3. Add `--apply --yes` when the list is right.

**In a terminal, `deepwash`, `deepwash clean`, `deepwash docker`, `deepwash purge`, `deepwash installer`, `deepwash uninstall`, `deepwash analyze`, `deepwash status` and `deepwash optimize` open the interface**, also with a path or a filter, and wait for a key. A script that somebody may start by hand needs `--json`, `--no-tui` or `--apply --yes`.

**Where no terminal can ask, `--apply` alone removes without a question.**

## Commands

| 1.x | 2.0 | What is different |
|---|---|---|
| `deepwash docker` | `deepwash docker --apply` | 1.x removed every container at once, running ones included. 2.0 lists, and removes only with `--apply`. By default it takes containers stopped for 7 days or more, images without a name and old build cache |
| `deepwash docker -f`, `--full` | `deepwash docker --all --apply` | Asks for the name of the engine. In a script, add `--confirm NAME`. It empties one engine, volumes included |
| `deepwash docker -i`, `--images` | `deepwash docker --select ID --apply` | Name each image. `deepwash docker --no-tui` prints the identifiers. What is selected by default goes too: to keep something, give it to `--exclude` |
| `deepwash docker -v`, `--volumes` | `deepwash docker --select ID --apply` | Name each volume. The same holds: what is selected by default goes too. A volume is never selected for you, except with `--all` |
| `deepwash clean` | `deepwash purge .` | 1.x listed the build output below the current folder. `deepwash clean` still works, but means something else: it lists the [caches](../README.md#caches) of your applications and developer tools. `purge` without a path searches the project folders of your home. One that is on a network, or given by another program, is only named: give its path, or add it to `purge_paths` |
| `deepwash clean PATH`, `deepwash c PATH` | `deepwash purge PATH` | `clean` takes no path any more, and `c` is refused, also alone |
| `deepwash clean PATH -e`, `--execute` | `deepwash purge PATH --apply` | Only selected items go. See below. `clean -e` without a path is refused as well: `deepwash clean --apply` removes caches, `deepwash purge PATH --apply` build output |
| `deepwash clean PATH -n NAME`, `--name NAME` | `deepwash purge PATH --name NAME` | In a repository, only when Git ignores the folder. Without one it is listed, not selected, and marked `may be unique` |
| `deepwash clean PATH -m SIZE`, `--min-size SIZE` | `deepwash purge PATH --min-size SIZE` | `--min-size` also works with `deepwash clean`, for caches |
| `deepwash clean -s`, `--system` | `deepwash clean` | 1.x emptied the Trash and the whole of `~/.cache`. 2.0 takes only the folders that it knows, lists them first, and removes them with `--apply`. It lists the Trash, and empties it only when you select it |
| Restart of Docker Desktop on macOS, with `--full` | None | Deepwash never starts nor stops an engine |

The letters `-e`, `-f`, `-i`, `-v`, `-n`, `-m` and `-s` have no meaning any more. They will not get another one in 2.x.

## What is removed by default

| | 1.x | 2.0 |
|---|---|---|
| Containers | All of them, also running | Stopped for 7 days or more |
| Images, volumes | None without `-i` or `-v` | Unused images without a name. Volumes never |
| Build cache | With `--full` | Unused for 7 days or more |
| Project folders | Every folder with a known name | Only when a project file shows what it is, in a [project](../README.md#what-is-selected) that you have not changed for 7 days |
| Folders with files tracked by Git | Removed | Refused |
| `.cache` inside a project | Removed | Not offered. Use `--name .cache` |
| `~/.cache`, with `-s` | Everything in it | Only what a [rule](../README.md#caches) names, and not while its program runs |
| Engine on another computer | Used, when Docker pointed to it | Refused, unless you name it with `--host` or `--context` |

2.0 also knows more kinds of folders. The [README](../README.md#projects) lists them.

To remove an item that is not selected, give its full path to `--select`. What is selected by default goes as well: to remove a few items only, choose them in the interface, or keep the others with `--exclude`. What is refused for safety stays refused.

## Exit codes

1.x gave 0 even when something could not be removed. 2.0 says what happened:

| Code | Meaning |
|---|---|
| 0 | Done, or nothing to do |
| 1 | Some items could not be removed |
| 2 | The command is not written correctly, or is a form of 1.x |
| 3 | Refused for safety |
| 4 | A service is not available, such as the container engine |
| 130 | Cancelled |

## Licence

2.0 is under `AGPL-3.0-or-later`. Versions up to 1.4.0 were published under the MIT licence and remain so. Using the program on your computer or in your company asks nothing of you. If you change it and give it to others, or let them use it over a network, you owe them the source under the same licence.
