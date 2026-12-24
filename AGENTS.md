# Deepwash

Deepwash frees disk space by removing project build output, unused containers, images and caches. It runs on Linux, macOS and Windows, in an interactive terminal interface or from scripts. It is written in Rust and licensed under AGPL-3.0-or-later.

It deletes people's files. When speed, size or elegance conflicts with safety, safety wins.

Goals, in order: never remove something the user did not agree to, find more reclaimable space than other tools, be faster than them, stay pleasant to use.

## Layout

| Path | Role |
|---|---|
| `crates/deepwash-core` | Scanning, plan, safety checks, removal, journal. Never prints, reads arguments or touches the terminal |
| `crates/deepwash` | Command line, text and JSON output, terminal interface |
| `crates/deepwash-bench` | Unpublished. Generates test data and measures speed |
| `crates/deepwash-fake-engine` | Unpublished. A container engine with made-up answers, for the tests of the two crates |

## Architecture

```
provider -> Plan -> Selection -> safety gate -> exec -> journal
```

- A **provider** scans one domain (projects, containers) and sends items as it finds them. It cannot remove anything.
- The **plan** is the single source for the terminal interface, the text output and the JSON output. None of them computes its own list. `Plan::record` alone turns scan events into a plan.
- The **selection** holds the ticked items. A ticked item is always available, and everything that blocks it is ticked too. An item that contains a known item which is not ticked, whatever the reason (excluded, `Data`, not available, hidden by a filter), cannot be ticked, and `apply` refuses it again after looking at the real places on the disk. An exclusion stays in the selection, covers everything inside the excluded folder and wins over every tick, also when a filter hides that folder. What holds the excluded folder stays as well, even when a new scan no longer lists it. `apply` checks both on the real places too. What the filters leave out goes to `Plan::hidden` for that reason, never out of the plan. Nested ticked items count once in totals. Each tick keeps the target that was shown: an identifier alone never decides a removal, so an item whose target changed, or an identifier present several times, is refused.
- The **safety gate** checks each item again right before its removal: path, identity, mounts, owner, keep list, guards.
- The gate then walks the whole item (`check_contents`): fresh size, and refusal of a protected name, another filesystem, a Btrfs subvolume, a mount, a folder of another user or anything unreadable at any depth. The removal lists each folder again and stops at a protected name that appeared meanwhile. Only folders are compared by device, because a layered filesystem gives its files other device numbers.
- **exec** removes only what the gate has cleared, and writes to the journal before and after.
- `apply` is the only way to remove an item. It opens the gate itself, takes the items from the plan through the selection, and skips an item located inside another selected one. An item whose blocker was not removed in the same run is skipped. Path items go first and wait for each other when one blocks another, so none of them can wait for an engine object. A path item also waits for the selected items located below its parent folder, whatever becomes of them: the `node_modules` at the top of a workspace holds the only install record, and the guard of each package needs it. What blocks an item comes before this order. Engine objects follow: containers, images, networks, volumes, build cache, whatever the order of the plan. Each one names the address of its engine, and is refused before any question when `EngineOps` gives another one. A panic inside one item becomes a failure of that item. Items that are never started (nested in another one, blocked, cancelled, refused choice) are reported but get no journal line, because nothing was touched. When the journal cannot be written before a removal, the item stays; when it cannot be written after one, nothing more is started. A run that was told to go on without its journal (`goes_on_without_journal`, set by `--no-journal`) turns it off at the first line that fails, before or after a removal, writes no later line and says so in the report.

Decisions that shape the code, and why:

| Decision | Reason |
|---|---|
| Only `exec` can delete or start a process | One place to audit. Clippy and a test enforce it |
| Folders are identified by device, file number and creation time | A path can be replaced between preview and removal, and file numbers are reused |
| Sizes carry their certainty: exact, at least, estimated, unknown | A partial scan must never look complete |
| Sizes are allocated bytes, shown in powers of 1000, with each hard-linked file counted once | This is the space really freed |
| The walker stops at the folders of the mount table, never at a change of device number | Btrfs subvolumes have their own device number inside one filesystem |
| A file with a name outside the measured folder counts as shared, not as recoverable | Removing the folder does not free it |
| The walker keeps hard-linked files in many small tables | One large table grows in the memory of each thread in turn and is never given back |
| The bytes of a file with names in two ticked items may be reported for neither | Each item is measured alone right before its removal, and a file with a name outside the item counts as shared. The gain of free space, measured on the disk, does include it |
| Cached results are for display only | Removal always relies on a fresh check |
| The journal writes each line at once but never forces it to disk | It survives a crash of the program, not a power cut, and removals stay fast |
| Threads and channels everywhere; the async runtime stays inside the container provider | The container client needs it, nothing else does |
| Objects are removed one by one, by identifier | What was previewed is exactly what goes |
| Every change of an engine is sent by `exec/engine/connected.rs`, through `Engine::request_change`. A container goes without its volumes and links, an image name by name without force and with `noprune`, a volume without force. Each of them takes the `Cleared` of the gate, which holds the `ForcePermit` that a forced removal needs, and refuses another kind of object, another engine, a name that was not cleared and a shorter age. Only this crate can ask the gate for one. A name that is empty or holds a `.` or `..` part is never sent | `EngineOps` and `Engine` are public, so without this any code could remove an object by its name, without the gate. One file to audit, and no second way. With `noprune`, a parent image without a name stays and may be listed by the next scan: it was not in the preview of this one |
| A removal without a usable answer is reported as not known, never as done nor as untouched, and one that the engine reports as failed (5xx) as maybe partly gone. Both count as failed. A connection that was never opened touched nothing | The engine may go on after the connection is cut |
| `providers/docker/image_names.rs` alone turns the answer of an engine into the names of an image: the tags, the digests that can be asked to go, and every digest it mentions. A digest that the engine puts among the tags is a name. Any other digest is one only when no name of its repository stands beside it | The three engines differ. The classic store of Docker keeps digests apart, and they are names. Its store of containerd puts names by digest among the tags, and lists one digest that may be derived. Podman does the same, and lists each repository with each digest of the image, most of which are no names. The tests hold a table of the three |
| An image loses its names one by one, without force, and goes with the last. Its identifier is used only when it has no name. Every name is shown, never cut | Docker and Podman refuse the identifier of an image with several names unless the removal is forced |
| When all names went and the engine did not say that the image was deleted, the image is looked up by its identifier | What is left is told only when it was seen |
| An image whose names went but which the engine keeps is a failure that says which names went. Once an answer says that the whole image was deleted, it counts as removed and its other names are not asked for | The engine answers with success. The cause may be another name or something that uses it, and the engine does not tell which |
| The age of the build cache is sent as a duration in seconds, in `until`, and never to Podman | Every version from 23 on reads it. Podman answers the same request in its own way |
| Every age of something that an engine dates is counted with the clock of that engine: its `SystemTime`, read at the end of the scan (`Snapshot::engine_time`) and again right before the build cache goes. When it is not said, no container and no cache record is ticked for its age, and the cache cannot be emptied by age. A row for every unused record (an age of 0 days, or `all`) needs no time and stays available | The engine applies the age with its own clock. With ours, an engine one hour ahead would take records that were shown as newer |
| The `older` row of the build cache holds the records unused for the chosen age and 31 minutes more: the longest time that this removal may last, 60 s for the question about the time and 1,800 s for the removal (`LONGEST_CACHE_REMOVAL`). The age sent is counted from that moment | The engine computes its limit again at each pass, so the limit moves while it works. So the row shows only what surely goes, and nothing used after the chosen age goes. A record between the two is shown in `newer`, and a long removal may take it. There is one exception: when a computer sleeps during the removal, its clock goes on and our time limit does not, so the limit moves by the length of the sleep |
| A record without a date of last use that was made after the scan goes with the `older` row, even when that row was ticked. This is accepted: such a record was made during this run of Deepwash and can be built again | The engine has no filter for it. The question that would show it also measures every volume, for up to 300 s, and leaves a moment all the same |
| The container plan is a pure function of the snapshot, which holds the time of the engine, and the options, in `providers/docker/plan/`. An item is ticked exactly when no reason stands against it, and starts as `Data` until its file lowers the level | A forgotten case stays unticked, and every unticked item can say why |
| The identifier of a container object is `KIND:OBJECT@ENGINE`, with the whole identifier or name of the object and the name of the engine. Every character that some shell reads is written `+XX`, because the Windows command prompt reads `%` | It is copied to `--select` on three systems, and must differ between engines and kinds. The target keeps the raw names, and the address of the engine |
| The target of a container object holds which engine it was found in: the identifier that Docker keeps, or for Podman, whose identifier changes at each question, its storage folder and the name of its computer. It is asked again at the start of each `apply`, right before an image goes and before the build cache is emptied. There the time of the engine is read last, because the 31 minutes of margin begin with that question. Another engine, or one that does not say which it is, loses nothing. An engine without it offers nothing, also with `all` | Another engine can start at the same address during the question, and desktop engines do take over the usual socket. The same image has the same identifier in two engines, and a removal by age names nothing at all. Two machines of Podman with the same computer name and folder look the same: there the random identifiers of containers and networks and the date of a volume protect, images do not |
| A socket is opened by its real path, found when connecting, unless that path is too long for a socket address | A link that moves afterwards leads nowhere else. A very short moment remains when another engine takes the real path itself |
| The build cache has two rows at most, `older` and `newer`. The newer one waits for the older one. The older one is not ticked when it holds a record without a proven age | Removing by age takes every older record too, and always the ones that were never used |
| The size of an image is what it shares with no other one, marked as an estimate | Images that share layers only with each other free these layers too when all of them go |
| Build records have no row | `docker buildx history` works on the selected builder, which a setting or a variable can make another one than the engine of `--host`, and its documentation does not tell whether it asks a question. Its plugin may be in the settings folder that Deepwash hides |
| The target of a row of the build cache holds its limit: a moment, or every unused record. The age that the engine asks for is counted from that moment to the time of the engine right before the removal. It is sent in whole seconds rounded up. A row without a limit is refused, and so is one whose age became shorter than the one that was shown | The engine removes cache records by age of last use, so the limit is all that says what goes. An age sent as it was at the scan would take records that were shown in the other row, and an age of zero means every unused record. A new scan moves the limit, so a tick on the older row does not survive it |
| The target of a container holds what the user agreed to: a stopped container with the dates of its last run, or, only for one shown as running with `all`, a container that runs. The gate compares it with the present state, and is the only one that gives out the permit (`ForcePermit`) which a forced removal needs. A container without this consent is refused | A container that ran again and stopped looks the same as before, except for its dates. A consent that is a setting of the run would also cover a container that was shown as stopped and runs now |
| Who uses the images, networks and volumes is asked again after the containers of the run are gone and before the first of these objects goes, and once more before each image with several names. An object in use stays, even when that was shown, and so does one whose use became uncertain. When this question fails, none of them goes | An engine protects a volume, and an image when its last name goes. It protects neither a network from a stopped container, nor the other names of an image: those go one by one without a look at the containers. Asking before each object would inspect every container each time, so an object that finds a user during the removals counts on the engine alone. An image that finds one while its names go loses all of them but the last |
| Each name of an image, all its names and digests together, and the creation date of a volume, are asked again right before the removal. A digest that was not shown keeps the image, unless it is the identifier of the image under the repository of a shown tag | A name can point to something newer than the preview, and an image pulled again by its digest has no new tag. Docker with its image store of containerd lists one digest only and tells the others, which it makes from the tags, when the image is inspected. An engine offers no removal that checks this itself, so a very short moment remains |
| The gate compares loosely to refuse (letter case, links, identity on disk) and exactly to accept (root, sandbox) | Another spelling of a path can only cost a refusal |
| No gate opens without a readable keep list, and a path whose tool has no guard is refused | A forgotten connection fails closed |
| The gate is also asked right after the scan, without the guards, and an item that it refuses cannot be ticked | A preview must not promise to remove a kept folder. This answer is for display only: `apply` opens its own gate |
| Open the gate right before removing. The mount table is read again for each item, before its first check and before its walk | The gate learns the identity of protected and kept folders once, when it opens, but a mount can appear at any time |
| On Linux the removal opens the item and each subfolder with `openat2` and `RESOLVE_NO_XDEV`, and refuses the item when the call is not available | A bind mount keeps the device number of its source, so nothing else shows that a folder is a mount that appeared a moment ago. There is no silent fallback |
| `exec/removal` works through open handles, never through full paths, and compares the identity of the item on the handle it empties | A parent or subfolder replaced by a link during the removal cannot lead outside. The standard library starts again from the path, so it does not give this |
| On Unix the walk opens a folder whose path is longer than the system accepts in several steps, each relative to the folder reached before | Holding a handle for each waiting folder would exhaust the open files of a wide tree, and ordinary paths pay nothing |
| The descent keeps its own stack and on Unix one open folder, and going back up checks the identity of the folder above | Thousands of nested levels need neither stack nor open files, and a folder moved elsewhere stops the removal |
| On Windows a busy entry is tried again for about 100 ms, then the removal stops and names it | Search and antivirus programs open new files for a moment. Waiting longer would hide a program that really uses the file |
| On Windows, where the filesystem lacks the newer deletion, only a read-only file with one name loses that attribute, and gets it back when the deletion fails | The attribute belongs to the file, not to the name: another name elsewhere would lose its protection |
| A folder without write permission inside the item gets it back; the parent of the item and a folder that must stay never do | Build output holds read-only folders, but nothing outside the item may change |
| The project scan puts three questions to Git for each repository (which folder it describes, its whole index, what it ignores), each about all candidates at once, and compares the names loosely: without letter case, and with every name outside ASCII equal to any other | A command line has a length limit, and macOS may store another form of the same name. A loose match can only cost a refusal |
| An item is announced unticked, and ticked at the earliest by the `Sized` event, which also brings the reasons found while measuring | Its age, and a change made to its packages, are known only when its files have been read |
| Deepwash, the programs that wait for it and the ones that `probe` starts do not make a project "in use". Any other child does | The shell that starts it stands in the project, and its own `git` runs there. `exec::probe` keeps the identifiers, also of a program that ends while the process table is read |
| Without a lock file beside it, a `node_modules` is covered only by the install record at the top of its workspace: the record must know the folder of the package, a lock file must still be beside the record, and both must be inside the same repository and scanned folder. npm (`node_modules/.package-lock.json`) and pnpm (`node_modules/.pnpm/lock.yaml`) write such a record. The packages of any other tool stay unticked | A lock file says what was planned. An installation of a few packages (`npm ci -w`, `pnpm install --filter`) leaves it whole, and a folder that no installation wrote may hold handmade files |
| A `node_modules` covered from above is ticked only when the record names every package directly inside it, scopes included, as a package of that very folder. The top `node_modules` of npm is compared in the same way, the one of pnpm, Yarn and Bun is not. Names are compared exactly, other hidden entries are not packages, a package in which npm marked something `extraneous` counts as unnamed unless it came in a bundle, and what npm records as a link must be one | npm with `install-strategy=linked` and `pnpm fetch` also name members in which they installed nothing. pnpm hoists other names to its top. A handmade folder with the name of a real dependency is not noticed |
| For pnpm the names are the dependencies of the importer, and the `hoistedLocations` of `node_modules/.modules.yaml` when that file is JSON | With `nodeLinker: hoisted`, a member also holds packages that it does not depend on directly |
| A `node_modules` of any tool is unticked, and refused by the guard, when it directly holds something that pnpm set aside: `.ignored`, `.ignored_NAME`, or `.ignored_NAME` inside a scope | pnpm moves there what stood in its way and it had not installed, so the files may be handmade. Projects that went from npm to pnpm are unticked too, which is accepted |
| A Python environment counts as locked only with a lock file beside it, even inside a workspace | uv installs a workspace into one environment at its top, so another one was made in another way, and nothing records its later changes |
| A scanned folder inside another one is reached from the outer one, and starts alone only when the outer walk did not reach it | It would lose the project around it |
| Without `--apply` the command line never opens the lock or the journal. With it, it takes both before the scan | A preview leaves no trace, and a second removing run says at once that another one works |
| `--no-journal` lifts the refusal of a journal that cannot be written, and the one of a lock that cannot be created because the disk or the quota is full. Every other problem of the lock stops the run. A journal that works is still written, until a line fails: then the run goes on, with one warning, and `history` shows an item that lost its last line as not finished | A full disk is when the tool is needed most. A lock held by another run always counts |
| Only a terminal on standard input makes Deepwash ask. The question goes to standard error, and so does the list with `--json` or when standard output is not a terminal. A list or a question that cannot be written stops the run, and what was typed before the question is thrown away | Output is often piped by a person, and standard output holds one document |
| A removing run stops when its list cannot be written, and goes on when the pipe closes later | Nothing goes without a preview. After it, the journal tells what a closed output cannot |
| Under `sudo`, the journal, the lock and the cache go to the home of the administrator when their place belongs to another account, and `history` reads them there too. The settings are still read from the home of the environment | macOS and `sudo -E` keep `HOME`, and folders owned by root in the home of the user would block every later run without `sudo`. Changing the owner of a folder inside a home that somebody else controls is not safe |
| Only options without a value may stand before the command. `--select`, `--exclude`, `--min-size` and `--older-than` belong to the commands that choose items, through `ItemChoice` | clap keeps one side only of an option given before and after the command, so a wish to keep something could be lost |
| An item that the filters hide is not removed, even named by `--select`, and an age counts only when the whole item was read | A filter is a promise about what stays |
| An item named by `--select` and refused is reported, and the others go on | One failure never stops the other items |
| `docker` asks every engine first and shows one list, one question and one report, but calls `apply` once per engine, with only the items of that engine. When the journal fails in one engine, the items of the next ones are reported as not started | An engine is one connection, and a run that lost its journal must not go on elsewhere |
| An engine that fails during the scan is reported with its cause, and the others go on. The exit code is 4 only when none could be used | One stopped engine must not hide the others |
| `--all` works on exactly one engine and needs its name: typed in a terminal, also with `--yes`, or given with `--confirm` where no terminal can ask. A wrong name, a missing one and several engines are refused before any connection. A terminal, `--yes` and the right `--confirm` together ask nothing | It takes running containers and volumes, and `--yes` is a habit |
| `--all` accepts `--exclude`, and what the excluded item uses stays too. `--select`, `--min-size`, `--older-than`, `--stopped-older-than` and `--cache-older-than` are refused with it, and `--confirm` without `--all --apply` | "Everything, but only some of it" has no clear meaning, while keeping something always has one |
| `--older-than` hides every image, volume and network, and `--min-size` what has no known size, and the list says how many and why | An engine does not say when these were last used, and an age counts only when it is known |
| The filters count the age of a container object with the time that its engine told at the scan (`run/ages.rs`). Without this time, `--older-than` hides everything, and it always hides the row of every unused build record | Every date of an engine comes from its own clock. That row also takes what is made after the scan |
| A Docker engine below API 1.42 (Docker 23) is listed with a note, its items are not available, and with `--apply` it is left out | Its filter of the build cache and its answers were never checked |
| An engine that is left out is named in a warning, beside the totals and in the question | The warning stands above a list that can be long |
| `sudo deepwash docker` is allowed, while `purge` refuses it. A root login without `sudo` gets the same warning from both | The socket of an engine often belongs to root, and no file of the user is touched |
| `docker` and the scan say on standard error what they wait for after 2 s, also with `--json` | Measuring the volumes of an engine can take minutes, and a silent program looks stuck |
| `clean` and the options of 1.x are answered before clap reads the command line | clap would only say that they are unknown |
| Colours are for Linux and macOS until the terminal interface comes | An older Windows console shows the codes instead of colours |
| `sysinfo` stays at 0.38 | Later versions need a newer Rust than our minimum |
| Eight path items are removed at once, engine objects one by one | Measured on 200 folders of 1,000 files: 3.1 s with one, 0.8 s with four, 0.5 s with eight |
| On macOS `/usr/bin/git` is never started. The Git of the developer tools is started by its own path, or Git counts as missing | That file only hands over to the developer tools, and opens an installation window when they are missing |
| `ssh://` engines go through the container client, which starts the `ssh` program of the system. This is the one exception to "only `exec` can start a process" | The client offers no other way. It happens only for an engine named by the user, on Linux and macOS, with a checked address and a server whose key is already known. The client looks for `ssh` in the raw `PATH`, so the engine is refused unless every entry of `PATH` is a full path and every `ssh` in them is one that `probe` would accept: the system goes on to the next one when it cannot start the first |
| A cancelled `ssh://` connection leaves its `ssh` running for up to 30 s, or 60 s without use once connected | The client starts it in the background and offers no way to stop it |
| Everything that chooses an engine goes through `DockerEnv`, and the functions of the client that read the environment themselves are banned | The rule about remote engines holds only if there is one place that chooses, and no test may reach the engine of the developer |
| The time limits of the engine are ours, on whole questions: 10 s to open (45 s over ssh), 60 s for a list, 120 s for all inspections together, those of containers found later included, 300 s for the disk usage, 60 s for each check before a removal, 300 s to remove one object, 1,800 s for the build cache. A cancel never cuts a removal, only the question about the uses before it | The limit of the client covers only the headers of an answer, and computing the disk usage reads every volume. Deleting a large object takes minutes on a slow disk, and a limit that is too short would report as not known what is still going on |
| Containers are read after images, volumes and networks, and every one is inspected, 8 at a time | An object used by a container that appeared meanwhile is seen as used. The list leaves out a size of zero, so only the inspection tells zero from unknown |
| A container that an inspection does not find is asked again without its size. The containers are then listed a second time: one that was not found counts as gone only when it is missing there too, and a new one is added | An engine also answers "not found" for a container that exists but whose writable layer is missing, or that it could not look up. A container taken for gone, or a replacement that is missed, would make its image, volumes and networks look unused |
| The complete list of images (`all`) is asked last, after the containers, and serves only to recognise the image of a container. Images that the usual list leaves out are not shown. When this list is missing, the scan goes on with a note | Engines leave out an image without a name on which another one is built. After a second build, a container of the first one would make every image `Unknown`. Asked last, it holds the image of every container read before it, unless that image was removed since |
| Engines older than API 1.52 give their disk usage through `docker system df`, always with `--host` | The client reads only the newer answer. The sizes of the program are rounded, so they are estimated |
| Dates are read with `time` | The other usual library has an open advisory without a fix |

### Risk levels

| Risk | Meaning | Ticked by default |
|---|---|---|
| `Safe` | Rebuilt automatically and cheaply | Yes |
| `Costly` | Rebuilt with a large download, or maybe not in the same version | No |
| `Data` | May hold something unique | Never, and never through "select all" |

When hesitating between two levels, take the higher one.

## Safety rules

- Nothing is removed without a preview. Scripts remove nothing without `--apply`, and `--dry-run` always wins.
- Protected locations are rows in `safety/protected/`, one file per system, compiled and tested on every system. For a new row, take the location from the documentation of the program that owns it, and say in the pull request when no documentation gives it. Add a line below it to `tests/hostile_paths.txt`, naming the row: a row without a line fails the tests.
- The home rows apply to two homes: the one of the environment and the one of the system account. Their entries are listed once, when the gate opens, so that the real folder behind `~/Documents` is protected even when it is on another disk. Every link on the way to a home or to a protected or kept folder is protected as well. The same rows apply to every folder directly below `/home`, `/Users` and `C:\Users`, because a directory user may have no account entry. Only the account's home opens the system folder that holds it (`/var/home`, `/root`), and a failed account lookup means that no gate opens. An account home that is missing or is not a folder (`/dev/null`) adds nothing. Tests give the gate a made-up account home and never read the real one, except those that start the program: it lists the names inside the home of the system account when a gate opens, whatever `HOME` says, because an environment variable must never weaken a protection.
- Container storage, virtual machine disks and device backups are protected rows. Containers are cleaned through their engine, never through these folders.
- On Linux, `/mnt/<letter>/...` may be a Windows drive seen from WSL: the Windows rows apply there too, to every drive letter and every profile. A drive mounted elsewhere through `automount.root` is not recognised.
- The gate compares every spelling of an item with the protected and kept folders: the path as given, the path after each link on the way, and the real path. Only the real path can open a system folder.
- The gate sees protected names such as `.ssh` in every spelling and directly inside the item. Deeper ones must be found by the walk that precedes a removal.
- When unsure, skip the item and show the reason. A folder that cannot be read is partial, never empty.
- Never offer a folder that contains files tracked by Git. Build output needs its project file beside or inside it; a name alone proves nothing.
- What may be offered in a project is a row of `providers/projects/rule_table.rs`, written from the documentation of the tool that makes the folder. A new row needs a case in `tests/markers.rs`. `ProjectGuard` finds the row again at removal time, so a condition belongs in the row or in `find_objection`, never in the scan alone.
- A project folder is refused when it holds tracked files, is a repository, or has a name that proves little (`dist`, `build`, `coverage`, names added by the user) and is not ignored by Git. When Git gives no answer, the scan lists the item unticked and the guard refuses it. An empty list of tracked files is an answer only when the repository describes its own folder (`core.worktree` can point elsewhere) and has an index.
- Inside a repository, a folder that Git does not ignore is never ticked, whatever its row: a file that is neither tracked nor ignored is saved nowhere. A folder counts as ignored when each entry directly inside it is, because `venv`, uv, pytest, mypy and ruff write a `.gitignore` that ignores the contents and not the folder.
- The filters of a run (`--min-size`, `--older-than`) are given to the guard, which reads the contents of every item again when there is one: what they leave out stays, even when it changed after the preview. A filter is not asked again for a ticked item inside another ticked one, only for the outer one.
- The guard refuses an item that the scan ticked as soon as one reason for ticking it is gone, and reads its contents again for that. An item ticked by hand is refused only for what refuses it in the scan.
- A project in which a program runs is never ticked, and the guard refuses it. When the running programs cannot be listed, nothing is ticked.
- A `CACHEDIR.TAG` file is a hint, not a proof: such a folder is `Costly`, and is not offered when it holds a project file or a repository at any depth, or when a scanned folder or the home is inside it. A cache of package sources is therefore refused here: it needs a provider of its own. `.terragrunt-cache` is `Data`, because a local state may live there.
- Hidden folders and installed software are not searched for projects, except the worktrees of coding agents in the places that their documentation gives.
- Never follow a link. Remove the link itself.
- Never cross into another filesystem.
- A container stopped for `stopped_days` or more is `Costly` and ticked: the only exception to "`Costly` is not ticked", decided by the owner. An unknown exit date, state or size of its own files, or an engine that does not say its time, makes it `Data`. A dead container, which the engine could not remove completely, is `Data` too, and one being removed is protected.
- An object used by a container that is not stopped, or by something that is not in the list, is protected. One used only by containers that may go is blocked by them, and never ticked.
- With `all`, every item of an engine that may be changed is available and marked, and keeps its reasons and its risk. `Data` is still not preselected: the command names each item to the selection.
- Running containers, tagged images and volumes are never ticked by default. Removing a container never removes its volumes.
- A container engine that is not local is refused, scan included, unless the user names it. Local means a Unix socket or a named pipe of this computer: `tcp://127.0.0.1` is not local. Only `--context` and `--host` name an engine; `DOCKER_HOST`, `DOCKER_CONTEXT`, the current context and `--context default` do not. The refusal comes before any connection.
- What an engine does not say is `None` or `Size::Unknown`, with a note when a whole part is missing, never zero or an empty list. `-1`, an absent field and a count that differs from the list all mean unknown.
- Whether an object is used is decided in `snapshot/` alone, with three values, and only `InUse::No` allows ticking. `in_use` says whether anything uses it, `used_elsewhere` whether something outside the list of containers does: a count of the engine above the containers found, another network, or other computers of a cluster. The plan needs both, because removing the listed containers changes nothing for the others.
- What a container uses is a `Uses`: every answer of the engine is added to it, nothing is ever taken away, and it starts as "not answered". A name that is not understood, or that leads to no listed object, is a doubt, with a note for each of the two, and one doubt makes every object of that sort `Unknown`, unless something else shows that it is used. Something new that an engine says is one more `add` or `doubt`, never an exception in the plan. The plan gets the names that are known with a mark that there may be more (`UsedNames`), never one instead of the other: a running container protects what it is known to use, whatever else it does not say. How many containers are not clear is counted once, for each kind of object (`unclear_containers`), and both the notes and the reasons of the plan read it.
- When the answers of an engine give different states for one container, the one that protects most is kept: an active state, then `Unknown`, `Dead`, `Created` and `Exited`. The exit date is dropped when the state kept is not one of a container that has ended.
- Names are compared loosely when they show a use: the beginning of a network identifier counts, and so does a mounted folder that is, holds or lies inside the folder of a volume. A container that mounts `/` therefore uses every volume. Links are not followed, because the engine may see other folders.
- A container can mount an image, and the engine does not check that when an image is removed by identifier. The engine gives the name that the user wrote, which may lead to another image today, so a mounted image is known only when that name is the whole identifier of an image in the complete list.
- The complete list of images, with the hidden ones, is asked only when a container names an image that the usual list lacks.
- An image is dangling only when it has no tag, and the engine says so or counts a digest among its names. An image with a digest and no tag is the old version that a new pull left behind, or was pulled by its digest. The classic store of Docker calls it dangling, the store of containerd and Podman do not. It is ticked by default on all three when nothing uses it, decided by the owner, and its row shows its names by digest.
- The differences of Podman are in `providers/docker/podman.rs`: its identifier changes at each question, it computes no shared size, its build cache is always given as empty, its default network has another name, it writes the name of a mounted image in another field, and a container may have no image at all. Podman 4 calls an untagged image dangling even when a local manifest list needs it, and says nothing about that list. So with a Podman below version 5, or whose version cannot be read, an untagged image that no container uses is `Unknown`, with a note.
- `unix://` is refused on Windows, and a socket path that starts with two separators is refused everywhere: Windows would contact the server of that name just by looking at the path.
- `docker` runs only through `probe`, only for `system df`, with an explicit `--host`, and without the settings and variables that could lead it elsewhere or start a helper program.
- One failure never stops the other items, and is always reported with its cause.
- File and container names are untrusted: clean them before display, and never pass them through a shell.
- `git` runs with repository hooks and programs disabled, only through `probe`, and only for `ls-files`, `rev-parse` and `check-ignore`. To ask about many paths at once, give them to `probe_with_input` with `check-ignore --stdin -z -v`, each starting with `./` so that none is read as a pattern; one path outside the repository or behind a link makes the whole question fail, and code 1 means that no pattern matches. Read the pattern of each answer: one that starts with `!` means that the path is not ignored, and without `-v` a Git older than 2.26 reports such a path as ignored. Two traps that settings do not close: `ls-files -m` runs the filters of the repository, so it is refused; a missing object of a partial clone starts a transport program, so fetching is off.
- A change to the protected paths, the gate or `exec` needs a test with a hostile case. Every fixed defect gets a test that fails without the fix.

## Commands

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

All three must pass before a commit. The minimum Rust version is 1.90. CI also runs them for Linux, macOS and Windows (macOS code is linted on a Linux machine, because macOS machines are scarce; the encryption library compiles C, so `CC_aarch64_apple_darwin` and `AR_aarch64_apple_darwin` are set to `true` there, which is enough because nothing is linked), builds with the minimum version, and checks dependency licences and advisories for the systems that are shipped (`targets` in `deny.toml`).

Windows code can be checked from Linux, without running it: `cargo clippy -p deepwash-core --all-targets --target x86_64-pc-windows-msvc -- -D warnings`, after `rustup target add x86_64-pc-windows-msvc`, or with `RUSTC_BOOTSTRAP=1`, `-Zbuild-std` and the `rust-src` component instead. The encryption library needs `CC_x86_64_pc_windows_msvc=true`, and as `AR_x86_64_pc_windows_msvc` a small script that only creates the empty file named by `-out:PATH`. That option is an argument, or a line of the UTF-16 file given as `@PATH`.

## Code style

- No comments in the code: no `//`, `/* */`, `///` or `//!`. If a line needs explaining, rename something or extract a well-named function. When a lint has to be lifted, give the reason in the attribute: `#[allow(..., reason = "...")]`. A decision worth remembering goes in this file.
- Names are full words that say what a thing is or does: `unreadable_folders`, not `unrd` or `n`. Functions start with a verb, booleans read as a yes or no question. No single-letter names, except `T` for a generic type.
- One responsibility per file. Group related files in a folder with a short `mod.rs` that only declares and re-exports. Split a file before it passes about 250 lines.
- Short functions, early returns, no deep nesting. No `unwrap` or `expect` outside tests.
- Errors are typed, and tell the user what happened and what to do next.
- Prefer the standard library, then a dependency already in the workspace. Do not add abstractions, options or dependencies for later.

## Tests

- Write the failing test first.
- Tests live in their own file next to the code (`selection/tests.rs`) or in the crate's `tests/` folder, never at the end of a source file.
- A test name states the expected behaviour: `running_container_is_never_removed`. Check what must stay as well as what must go.
- Tests never touch the real home folder or a real container engine. Use temporary folders and fakes. `DEEPWASH_SANDBOX` makes the gate refuse everything outside one folder, container objects included.
- Tests of the command line start the program through `tests/commands/support.rs`, which gives it a made-up home, the sandbox and a `DOCKER_HOST` that leads nowhere, so that a test which forgets `--host` fails. Tests of `docker` use `deepwash-fake-engine` and leave the sandbox out, because the sandbox refuses every container object. Tests of the question run in the program itself and start themselves again with that environment.
- `tests/docker_real/` is the only test of real engines. It runs only in the workflow `real-engine.yml`, which no release waits for, with `DEEPWASH_REAL_DOCKER=1` and the socket of a throwaway engine, and removes everything that this engine holds. It refuses a socket below `/run`, a socket without the file `this-engine-may-lose-everything` beside it, and an engine that already holds a container, an image, a volume or a network. Keep these refusals, and never run it on the engine of a machine that somebody uses. The workflow looks for the last line that the test prints, so a test that did not run fails. A step that an engine refuses is named, the others go on, and the test fails at its end.
- A test that the machine cannot run (a mount, a symbolic link on Windows) says `NOT RUN` and passes, because `cargo test` has no other way. `DEEPWASH_TEST_RUN_ALL=1` turns that into a failure, and CI sets it.
- Keep decisions in pure functions, so that they are tested without a disk, an engine or a terminal.
- The totals walk of `deepwash-bench` stays independent of the walker it tests: they share no code.

## Platforms

- Platform code stays in `platform/`. Keep `unsafe` blocks inside small functions there that expose a safe interface.
- A feature works on the three systems, or says clearly that it is not available. It never fails silently.
- What a system does not tell is `None`, never a guess. A folder listing on Windows leaves the owner and the link count undetermined; `metadata` on the path gives both, unless the system denies reading the owner. The gate refuses an item whose owner is undetermined. The walker reads the link count of large files and package stores only, and marks the size as estimated for the others.
- `read_dir_meta` refuses a link, even written with a trailing slash, so resolve a folder given by the user before listing it. The walker needs resolved full paths too: it would miss a mount below a path that goes through a link. A mount skipped inside a folder leaves its size exact, so callers ask the mount table themselves. The mount table is loaded whole or not at all.
- On macOS `read_dir_meta` asks for many entries per call with `getattrlistbulk`, and takes files and links from that answer. Everything else is read alone, and so are an entry with a missing attribute, a compressed file and a file whose content is not on the disk: the answer has no link count for a folder, and describes the folder hidden by a mount instead of the mounted one. Only APFS and HFS+ are listed this way: elsewhere the system imitates the call and silently leaves out the entries it cannot look up. A volume that ignores owners is not, because the answer may hold other owners, nor is one mounted with `union`, because the call shows its upper layer only.
- On Windows every small file outside package stores enters the hard-link tables, because listings give no link count. Measuring several million files at once uses more memory than the budget: about 270 MB for 3 million, estimated and not measured.
- On Windows the journal is as private as `%LOCALAPPDATA%`, since Deepwash does not change rights there.
- On Windows the gate refuses a network share unless it holds the home folder: it may be another name of a local disk.
- On Windows the system gives the working folder and the file of a program as they were typed, through a junction or with a short name, so the real paths are compared as well. Paths on a share are resolved too, because a home may be on one: a dead share can slow the scan, which is accepted. On macOS the file of a program is given as it was typed, through a link or relative, so `proc_pidpath` is asked as well; the working folder is already real.
- On Windows a volume mounted in a folder looks like a junction. The mount table lists it, and the walk also reads where each junction leads, so an item that holds one is refused.
- Common traps: junctions on Windows are links; macOS and Windows ignore letter case; macOS privacy settings can hide a folder; bind mounts on Linux keep the same device; file names may not be valid Unicode.
- On Windows the totals of `deepwash-bench` are file lengths, not allocated bytes, and a hard-linked file counts once per name.

## Performance

- Read each folder once per run. Show results as they arrive, and sizes afterwards.
- Never block the interface: scans run in the background and can be cancelled.
- Budgets on a 16-thread machine with a warm cache: 3 million entries sized in 3 s with less than 200 MB, project discovery in 2 s with a first result in 300 ms, first frame in 50 ms.
- Measure with `cargo run --release -p deepwash-bench -- measure PATH` before and after a change that claims to be faster. CI runs `speedup --files 200000` and fails when the parallel walk is less than 2 times faster than one thread, or 1.4 times with three threads, in each of three rounds: the first round that reaches the limit passes.

## Command line contract

Scripts depend on these, so changing one is a breaking change:

- Exit codes: 0 success or nothing to do, 1 some items failed, 2 bad usage, 3 refused for safety, 4 a required service is unavailable, 130 cancelled.
- The first Ctrl-C cancels: the items being removed are finished, the run ends normally and the document has `cancelled: true`, also at the question, where a thread of its own reads the answer. A second one leaves at once with 130, without a document.
- When several codes apply: 130, then 1, then 3 when everything chosen was refused, then 0. Answering no to the question gives 0.
- `--json` writes one document to standard output, with a `schema_version`, also after an error. Messages go to standard error. Sizes are bytes with their certainty, dates are seconds since 1970. What a removal freed is `bytes`, with a `certainty` beside it only when it is not exact, and `null` when it is unknown. The lines of the journal follow the same rule, without `bytes` when it is unknown. It is unknown for every item that may be partly or wholly gone: partly removed, stopped by a defect, or without a usable answer of the engine. The history says the same for an item without its last line.
- The identifier of a path item is its full path in the form of `escape_text`. In JSON, `path` is the exact path, and `null` when it is not valid Unicode: the identifier then stands for it. `--select` and `--exclude` accept both, and refuse a text that is the identifier of one item and the path of another.
- `docker` adds `engines` to the document (`name`, `address`, `kind`, `local`, and `problem` when it was left out), and `kind` and `engine` to each item. `purge` has none of them.
- An engine that is remote and not named, or a context that cannot be used, gives 3. An unknown context or a wrong address gives 2, and no engine at all 4.
- `errors` names every chosen item that is still there after a removal, refused or failed, with its reason.
- Options removed since 1.x are rejected with the new form printed. They are never silently given another meaning.

## Adding a provider

1. Write tests on a temporary folder or a fake: what is offered, what must never be, what is ticked by default.
2. Implement `Provider`. Send each item as soon as it is found, and its size later.
3. Choose the risk level, and explain every skipped item.
4. Add a guard that checks the same conditions again at removal time.
5. Connect it to the command line, then to the terminal interface.

## Commits and branches

- One subject line, no description and no trailer: `feat(core): add safety gate`.
- Use `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `ci` or `chore`. Say what changes for the reader, not which files moved.
- One commit is one coherent change that passes the three commands above.
- `v2` holds the 2.0 work. `main` stays on 1.x until 2.0.0, and merging a pull request into it publishes a release.
- Never push, tag, publish or open a pull request unless the owner asked for it.

## Writing

- Code, interface text, documentation and commits are in English, in plain words.
- Never name another cleanup tool in code, documentation, interface text or commits. Do not copy code or rule tables from one: work from the documentation of the tool that owns the files.
- `docs/` is ignored by Git and holds local working notes. Do not commit it.
- When a decision here changes, update this file in the same commit.
