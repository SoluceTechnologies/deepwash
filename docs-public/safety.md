# What Deepwash never does

Deepwash deletes files, and **what `clean`, `docker` and `purge` remove is gone for good: they do not use the Trash**. The other commands work in another way:

- [`deepwash installer`](installer.md) moves old installers to the Trash, unless you add `--permanent`.
- [`deepwash uninstall`](uninstall.md) lets the program that installed an application remove it, which is for good on Linux and Windows. On macOS the application goes to the Trash. What an application leaves behind always goes there.
- [`deepwash analyze`](analyze.md) moves what you choose to the Trash, and never removes anything for good.
- [`deepwash optimize`](optimize.md) frees nothing. One of its tasks lets a program write its own files again, and delete those that are out of date.

These rules hold everywhere, and some of them name the commands that they are about:

- Nothing is removed until you ask for it. The interface shows a review and asks for a confirmation. The text commands only list, until you add `--apply`: then they show the list and ask in a terminal. In a script, `--apply` is your agreement.
- `clean`, `docker`, `purge` and `installer` offer something only when it is known what it is: a folder by the files beside or inside it, an installer by its name and its content. A folder that holds files tracked by Git, or that is a repository itself, is refused. In `analyze`, you choose yourself, also a whole repository.
- Build output is selected only in a project that you have not changed for 7 days: see [What is selected](purge.md#what-is-selected). What may be the only copy of your work is never selected for you.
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

## Limits

- A server that does not answer any more can hold up `clean`, `docker`, `purge`, `installer`, `uninstall` and the selection in `analyze`, because Deepwash first looks at the folders that it must never remove. On Linux this happens when a link in your home, or a folder in `keep`, leads to a folder *inside* the server, such as `~/Music` to `/mnt/nas/Music`. On macOS and Windows, a server mounted directly in your home is enough. Deepwash then says what it waits for: connect the server, or unmount it.
- A folder in `keep` that the system mounts only when it is needed is known by its path alone until then. Deepwash does not recognise it under another name, such as the same folder on a second mount.
- No person has used Deepwash with Docker Desktop, Podman machines, rpm-ostree, or the Flatpak programs of the whole system yet.

## Something went wrong?

Open an [issue](https://github.com/SoluceTechnologies/deepwash/issues) with the version, your system, the command and what it printed. `--no-tui --debug` prints more. The output holds the names of your folders, so read it before you post it.
