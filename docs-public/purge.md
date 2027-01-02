# Purge: build output of projects

```bash
deepwash purge
deepwash purge ~/work --older-than 30
```

Without a path, `purge` searches the folders of your home that hold projects, such as `Projects`, `Code`, `dev` or `src`. Set `purge_paths` in the [settings](settings.md) to choose them yourself. One that is on a network, or given by another program such as an encrypted folder, is named and not searched: give its path, or add it to `purge_paths`.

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

## What is selected

An item is selected when it can be rebuilt at little cost, and when nothing changed for 7 days, neither inside the folder nor in its project.

- **The project** is the whole Git repository. When you change one file of `frontend/`, the build output of `backend/` in the same repository is not selected either. Without Git, the project is the outermost folder with a project file. Your home folder never counts as one, even when it is a repository.
- **A change** is a visible file with a recent date. A new clone and a `git pull` count, because they date files today. Hidden files and folders, `*.log`, `*.tsbuildinfo` and the build output itself do not. Deepwash does not notice that a file was deleted. When a part of the project cannot be read, nothing in it is selected.
- **Only what it searches counts.** With `deepwash purge PATH`, it does not look at the rest of the repository.
- **Using a project is not a change.** Deepwash cannot see that you run a project every day without changing it, so its old build output can be selected.
- **The age in the list** is the one of the newest file inside the folder, not of the project. The packages of a project that you changed this morning can show 90 days.

## What may be the only copy

Some folders look like build output but may hold work that is saved nowhere. They are never selected for you, and are marked `may be unique`, so look inside first:

- a folder that Git neither tracks nor ignores;
- `dist`, `build`, `coverage` or a name of yours, in a project without a Git repository. In a repository, they are offered only when Git ignores them;
- a folder with a repository deeper inside;
- the build output of a project kept with Subversion, Mercurial, Jujutsu, Sapling, Bazaar, Darcs, Fossil, CVS, Plastic SCM, Perforce or a local workspace of Team Foundation, because Deepwash asks only Git which files belong to a project. Perforce is seen by its file `.p4config`, when there is one;
- a Python environment that holds something of yours, such as `venv/src` or `venv/main.py`;
- packages that you changed after the installation, or that it did not install;
- a folder of which a part cannot be read. This one is not removed at all.

The list gives the reason for every item that is not selected. Packages without a lock file stay unselected too, because other versions may come back. Deepwash asks `git` about each project that is in a repository: without that program, these projects are listed, but not removed.

## Programs that are running

Deepwash does not remove build output while a program works in its project, not even when you select it yourself. Here the project is only the folder that the list shows above the item, not the whole repository. Small programs count too: from within a project, `deepwash purge . | less` finds `less` there. Leave the folder first, or close the program.

**It sees only the programs of your own account.** The system does not tell where the others work. So a project that a web server or a container of Docker uses, and that nobody changed for 7 days, looks like any other quiet project: put it in the keep list, or unselect it.
