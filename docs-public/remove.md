# Removing Deepwash

```bash
deepwash remove           # names every file, and removes nothing
deepwash remove --apply   # asks first
```

This takes the totals of the last scan, the program, the settings and the history, and nothing else. `--keep-settings` leaves the settings.

- **The settings and the history go only when the program is really gone.** A Deepwash that stays needs them: without your keep list, the next run could remove a folder that you keep. So they stay when the program cannot be removed, when you stop the run before, and when a file `deepwash` is found somewhere else, in your `PATH` or in the usual folders. It may be another copy, which a scheduled task starts. Version 1.x does not know `remove` and does not need these files. The preview and the result then say what to do, in this order: first the program, then the folders.
- **Before you start**, close every other Deepwash and stop the scheduled ones. A copy under another name is not seen. The settings are those of this home folder: when other computers or containers use the same one, they lose their keep list too.
- **The program goes the way it came.** A package of apt goes through `dpkg`, which asks for the rights of the administrator and removes it for every account of the computer. One of Cargo goes through `cargo uninstall`. With Homebrew, the command is shown and you run it, because `brew uninstall` may also remove other formulas that nothing needs any more. A file that you copied yourself is removed by Deepwash, unless it stands in a folder of the system or is in your keep list.
- **On Windows**, a program that runs cannot be removed. Delete `deepwash.exe` yourself when the command has ended, and then the two folders that it names.
- **When a package manager fails**, run the command again first. Nothing of yours was lost: the settings and the history are still there.
- **What is left for you gives the exit code 0 too**, because everything that Deepwash could do is done. In a script, read `own_removal.program.removed` with `--json`.
- A file that Deepwash did not write stays, also in its own folders, and is named. So does a folder of Deepwash that a link leads to, with all it holds, the real file behind a link, and what is in your keep list.
- The files of the apt repository are named and stay, with the command that removes them. So do the history and the lock of `sudo deepwash docker`, which are in the home of the administrator.
- While another run removes something, nothing goes. With settings that cannot be read, nothing goes either, because the keep list is not known: correct or delete the file first.
- A completion script that you made yourself stays.
