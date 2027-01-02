# Settings and files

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
| `recent_days` | Build output is not selected when it, or its [project](purge.md#what-is-selected), changed in this number of days | 7 |
| `stopped_days` | A container stopped for this long is selected | 7 |
| `cache_days` | Build cache unused for this long is selected | 7 |
| `threads` | Number of threads that read the disk | one per core |
| `theme` | `auto`, `dark` or `light`. A terminal with 16 colours shows few of them with `light` | `auto` |
| `reduced_motion` | No animation | `false` |

On Windows, write paths between single quotes: `'C:\Users\Zoe\Projects'`. When the file cannot be read, or holds a key that Deepwash does not know, nothing is removed until it is corrected: a misspelled `keep` would protect nothing. The lists still work, and name the key.

## Files

| | Linux | macOS | Windows |
|---|---|---|---|
| Settings | `~/.config/deepwash` | `~/.config/deepwash` | `%APPDATA%\deepwash` |
| History | `~/.local/state/deepwash` | `~/Library/Logs/deepwash` | `%LOCALAPPDATA%\deepwash\log` |
| Last totals | `~/.cache/deepwash` | `~/Library/Caches/deepwash` | `%LOCALAPPDATA%\deepwash\cache` |

On Linux, `XDG_CONFIG_HOME`, `XDG_STATE_HOME` and `XDG_CACHE_HOME` are honoured.

- The history has a line before and after each removal, so an interrupted run can be seen. It is in `journal.jsonl`, and the oldest part goes when it grows over about 50 MB. On Linux and macOS, only you can read it. A run that only lists does not write it.
- The last totals are what the overview shows while it scans. Only the overview keeps them. Every removal drops the one of its tool, and one that moves something to the Trash drops them all.
