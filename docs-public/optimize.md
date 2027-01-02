# Optimize: what this computer needs

```bash
deepwash optimize
```

This page checks a few things that go wrong on many computers without a word, and says what it found. Every check only looks. Nothing here frees space, and nothing here promises more speed.

![Optimize: a task that is useful now and selected, one that is only useful when a site does not open, and a report about two services that failed](pictures/optimize.svg)

**Deepwash can do a few tasks itself.** Each one shows why it is useful, what it does and the whole command. It is selected only when a check found that it is needed, and never when it needs an administrator. Nothing is done before you confirm.

| Task | System | Offered |
|---|---|---|
| Renew the list of file types, and the list of apps for file types | Linux | When something in your home is missing from the list |
| Forget stored addresses of web sites | All, on Linux with `systemd-resolved` only | Always, never selected: nothing tells whether it is needed. It helps when a site opens the wrong page since its address changed. On macOS it asks for your password |

**Everything else is a report.** It has no box, because only you can decide, and it names a command that shows more: services that failed, programs to start at login that are gone, packages that nothing needs any more, new settings beside yours after an update, commands whose file is gone, a drive that is never told which space is free, settings files that cannot be read, drives that Windows has not optimised for weeks, and updates that wait for a restart.

- "fine" means that the check found nothing. "not known" means that it could not tell, never that something is wrong.
- A check that gets no answer ends after 10 seconds, and the others do not wait for it.
- **The program that renews the list of file types also deletes and replaces files**: the `.xml` files below `~/.local/share/mime`, outside its folder `packages`. Deepwash starts it only when that program made every one of them. With one that you made, the task is not available, and names it.
- The file types are looked for in `~/.local/share` only, also when `XDG_DATA_HOME` leads elsewhere.
- On Linux, services and the drive are checked with systemd. Another weekly task for the drive, as with `cron`, is not seen.

## Touch ID for sudo

```bash
deepwash touchid
```

On macOS 14 or newer, `sudo` can ask for your fingerprint before your password, when one line of `/etc/pam.d/sudo_local` is active. This command says whether it is, and lists the steps to switch it yourself. **It only looks: nothing is changed**, because one wrong line in that file stops `sudo` for everybody. On other systems, it ends with the exit code 4.

- The steps begin with a root shell in a second terminal. Keep it open until `sudo` has accepted you in the first one.
- It warns when `/etc/pam.d/sudo` holds rules that Apple did not write, such as a second factor, because an accepted finger skips them. It also warns when an organisation manages these files.
- **The password is still asked** over ssh and everywhere else outside the session of the desktop, because [the module of Apple](https://github.com/apple-oss-distributions/pam_modules/blob/main/modules/pam_tid/pam_tid.c) checks that. Terminal multiplexers leave that session, [as the authors of another module explain](https://github.com/fabianishere/pam_reattach).
