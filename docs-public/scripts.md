# Scripts and JSON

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
