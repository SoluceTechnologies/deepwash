# Uninstall: applications

```bash
deepwash uninstall
deepwash uninstall vlc --no-tui   # what would go, and why, without removing it
deepwash uninstall vlc --apply
```

`uninstall` lists your applications with their source and their size, and with the date of their last use on macOS. Below each one stands what it would leave behind. Nothing is selected for you, and `a` selects nothing here.

![Uninstall: applications with their size and source, what one of them leaves behind below it, and two that cannot be uninstalled with their reason](pictures/uninstall.svg)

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
