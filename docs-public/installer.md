# Installer: old installers

```bash
deepwash installer
deepwash installer --permanent
```

`installer` lists the installers that came at least 14 days ago, in your download folder and on your desktop: `.dmg`, `.pkg`, `.msi`, `.exe`, `.deb`, `.rpm`, `.AppImage`, `.iso` and the like, and an archive that holds nothing else but a readme or a licence. It looks inside each file, so a program that only ends in `.exe` is not one.

- It selects nothing by itself. A disk image (`.dmg`, `.iso`) may be one that you made, and an AppImage may be the program that you use: both are marked `may be unique`. What you select goes to the Trash, and its space is free when you empty the Trash.
- `--permanent` removes it at once. On Windows this is the only way, because Windows may destroy a file that it announced for the Recycle Bin.
- An item on another disk than your Trash is left alone, without `--permanent`.
- An AppImage that one of your own launchers starts, or that runs, is left alone. So is a file that is only in the cloud.
- A download folder on a server is named, and not searched: it may not answer.
