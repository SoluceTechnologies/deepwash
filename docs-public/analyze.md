# Analyze: where the space goes

```bash
deepwash analyze
deepwash analyze ~/Videos
```

Without a path, it reads your home folder. The largest folders and files come first, and the sizes grow while it reads. **Nothing is removed for good here**: what you select can be moved to the Trash, and its space is free once you empty the Trash. As text or JSON, `analyze` only looks.

![Analyze: the folders of a home with their share, size and age, and one of them selected for the Trash](pictures/analyze.svg)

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
