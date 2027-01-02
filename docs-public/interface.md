# The interface

Type `deepwash`. It looks at the caches of your account, at the container engines of this computer, at your projects and at old installers, and shows how full your disk is, what each could free, and a total. Installers go to the Trash, so they are not part of the total. Nothing goes from this page.

To uninstall an application, press `6`: applications are not part of these totals, because nobody can rebuild them.

1. Choose Clean, Docker, Purge or Installer with the arrows, then press `Enter`.
2. Look through the list. `[x]` goes, `[ ]` stays, `[-]` cannot be removed. The lower part of the page says why.
3. Select or unselect with `Space`, then press `Enter` to see the review: exactly what goes, and nothing else. When you selected something that Deepwash had left unselected, the review repeats why.
4. Press `Enter` again for the last question, and answer it.

![The review: three folders of two projects, 2.2 GB, under the title "Will be removed permanently"](pictures/review.svg)

If you would rather see text first, this only lists and removes nothing:

```bash
deepwash purge --no-tui
```

## Keys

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

Analyze has keys of its own, and no keep list, no "select everything" and no groups: see [Where the space goes](analyze.md).

During a removal, `Esc` or Ctrl-C stops after the items being removed. A second Ctrl-C leaves at once.

An item marked `slow to rebuild` can be downloaded or built again, but it is large or may come back in another version. A container marked `loses its files` goes with the files written inside it, and the settings of a network marked `loses settings` may be saved nowhere else. An item marked `may be unique` may exist nowhere else, or not come back the same, and the mark is red when it may be the only copy, such as a volume, or a folder with a Git repository deep inside: `a` never selects it, and removing it asks for the key `y`.
