# Commands and options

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
