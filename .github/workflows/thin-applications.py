import os
import plistlib
import shutil
import signal
import struct
import subprocess
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path

SOURCE_OF_THE_LIST = (
    "https://formulae.brew.sh/api/analytics/cask-install/365d.json, "
    "2026-01-02 to 2027-01-02, read on 2027-01-02: "
    "the 40 casks installed most that put an application in /Applications"
)
CASKS_WITH_ONE_DOWNLOAD = [
    "google-chrome",
    "ghostty",
    "claude",
    "iterm2",
    "obsidian",
    "firefox",
    "tailscale-app",
    "stats",
    "rectangle",
    "discord",
    "cc-switch",
    "warp",
    "android-studio",
    "ollama-app",
    "betterdisplay",
    "antigravity",
    "maccy",
    "whatsapp",
    "utm",
    "iina",
    "localsend",
]
CASKS_WITH_A_DOWNLOAD_FOR_EACH_ARCHITECTURE = [
    "visual-studio-code",
    "docker-desktop",
    "libreoffice",
    "chatgpt",
    "orbstack",
    "blender",
    "postman",
    "grok-build-app",
    "dbeaver-community",
    "zed",
    "opencode-desktop",
    "spotify",
    "raycast",
    "vlc",
    "slack",
    "brave-browser",
    "drawio",
    "lm-studio",
    "notion",
]

CASKS_OF_AN_ORDINARY_MAC = [
    "microsoft-word",
    "microsoft-excel",
    "microsoft-powerpoint",
    "microsoft-outlook",
    "microsoft-teams",
    "zoom",
    "microsoft-edge",
]
CASKS_BEFORE_THE_ORDINARY_ONES = 5
HOMEBREW = "Homebrew"
ORDINARY = "ordinary Mac"
GROUPS_OF_BROWSERS = {
    "Google Chrome": {HOMEBREW, ORDINARY},
    "Firefox": {HOMEBREW, ORDINARY},
    "Microsoft Edge": {ORDINARY},
}

APPLICATIONS = Path("/Applications")
LEFT_OUT = ("Xcode", "Safari", "IDLE", "Python Launcher")
ARCHITECTURE = "arm64"
GIGABYTE = 1_000_000_000
LEAST_FREE_TO_INSTALL = 20 * GIGABYTE
LEAST_FREE_BESIDE_A_COPY = 5 * GIGABYTE
LAST_START = 42 * 60
TIME_TO_INSTALL = 420
TIME_TO_CHECK = 180
TIME_TO_APPEAR = 20
TIME_TO_STAY = 6
FAT_HEADERS = {b"\xca\xfe\xba\xbe": (20, ">iiIII"), b"\xca\xfe\xba\xbf": (32, ">iiQQII")}
MOST_ARCHITECTURES = 20
ARM_64 = 0x0100000C
LONGEST_REASON = 110
LARGEST = 10


@dataclass
class Row:
    name: str
    origin: str
    version: str = "?"
    kind: str = "one architecture"
    before: int = 0
    after: int = 0
    checks: dict = field(default_factory=dict)
    left_universal: int = 0
    reason: str = ""

    def find_groups(self):
        groups = set(GROUPS_OF_BROWSERS.get(self.name, ()))
        if self.origin in CASKS_WITH_ONE_DOWNLOAD + CASKS_WITH_A_DOWNLOAD_FOR_EACH_ARCHITECTURE:
            groups.add(HOMEBREW)
        if self.origin in CASKS_OF_AN_ORDINARY_MAC:
            groups.add(ORDINARY)
        return groups

    def was_right_before(self):
        return self.checks.get("signature before") == "yes" and self.checks.get(
            "gatekeeper before"
        ) in ("yes", "not checked")

    def is_right_after(self):
        return self.checks.get("signature after") == "yes" and self.checks.get(
            "gatekeeper after"
        ) in ("yes", "not checked")

    def find_saved(self):
        return self.before - self.after if self.after else 0


@dataclass
class Answer:
    code: int
    text: str


def run(words, seconds=TIME_TO_CHECK):
    try:
        program = subprocess.Popen(
            [str(word) for word in words],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )
    except OSError as error:
        return Answer(127, str(error))
    try:
        output, _ = program.communicate(timeout=seconds)
    except subprocess.TimeoutExpired:
        os.killpg(program.pid, signal.SIGKILL)
        program.communicate()
        return Answer(124, f"no answer after {seconds} s")
    return Answer(program.returncode, output.decode("utf-8", "replace").strip())


def find_free():
    return shutil.disk_usage("/").free


def read_architectures(file):
    with open(file, "rb") as content:
        magic = content.read(4)
        if magic not in FAT_HEADERS:
            return []
        length, form = FAT_HEADERS[magic]
        count = struct.unpack(">I", content.read(4))[0]
        if not 0 < count <= MOST_ARCHITECTURES:
            return []
        table = content.read(length * count)
    if len(table) < length * count:
        return []
    return [struct.unpack_from(form, table, length * index)[0] for index in range(count)]


def is_to_be_thinned(file):
    try:
        architectures = read_architectures(file)
    except OSError:
        return False
    return ARM_64 in architectures and len(set(architectures)) > 1


def measure(bundle):
    size, universal, counted = 0, 0, set()
    for folder, folders, files in os.walk(bundle):
        for name in ["", *files, *(one for one in folders if Path(folder, one).is_symlink())]:
            path = Path(folder, name)
            found = path.lstat()
            identity = (found.st_dev, found.st_ino)
            if identity in counted:
                continue
            counted.add(identity)
            size += found.st_blocks * 512
            if name and path.is_file() and not path.is_symlink():
                universal += is_to_be_thinned(path)
    return size, universal


def read_information(bundle):
    try:
        with open(bundle / "Contents" / "Info.plist", "rb") as file:
            return plistlib.load(file)
    except (OSError, ValueError, plistlib.InvalidFileException):
        return {}


def shorten(text, bundle):
    text = text.replace(f"{bundle}/", "").replace(f"{bundle}: ", "").replace(str(bundle), "")
    lines = [line.strip() for line in text.splitlines() if line.strip()]
    return " / ".join(lines[:2])[:LONGEST_REASON]


def verify_signature(bundle):
    answer = run(["codesign", "--verify", "--deep", "--strict", "--verbose=1", bundle])
    return ("yes", "") if answer.code == 0 else ("no", shorten(answer.text, bundle))


def ask_gatekeeper(bundle):
    answer = run(["spctl", "--assess", "--type", "execute", "-vv", bundle])
    if "override=" in answer.text:
        return "not checked", ""
    return ("yes", "") if answer.code == 0 else ("no", shorten(answer.text, bundle))


def read_requirement(bundle):
    answer = run(["codesign", "--display", "--requirements", "-", bundle])
    lines = [line for line in answer.text.splitlines() if "designated => " in line]
    return lines[0].split("designated => ", 1)[1] if lines else None


def meets(requirement, bundle):
    if requirement is None:
        return "none"
    words = ["codesign", "--verify", "--ignore-resources", "-R", f"={requirement}", bundle]
    return "yes" if run(words).code == 0 else "no"


def validate_ticket(bundle):
    answer = run(["xcrun", "stapler", "validate", bundle])
    if answer.code == 0:
        return "yes"
    return "none" if "does not have a ticket" in answer.text else "no"


def list_processes(bundle):
    answer = run(["ps", "-ax", "-o", "pid=", "-o", "comm="])
    found = []
    for line in answer.text.splitlines():
        number, _, program = line.strip().partition(" ")
        if program.strip().startswith(f"{bundle}/"):
            found.append(int(number))
    return found


def end_processes(bundle):
    for kind in (signal.SIGTERM, signal.SIGKILL):
        for number in list_processes(bundle):
            try:
                os.kill(number, kind)
            except OSError:
                pass
        if list_processes(bundle):
            time.sleep(2)


def start_once(bundle):
    run(["sudo", "-n", "xattr", "-dr", "com.apple.quarantine", bundle])
    answer = run(["open", "-n", "-g", "-j", bundle], 60)
    limit = time.monotonic() + TIME_TO_APPEAR
    while answer.code == 0 and time.monotonic() < limit:
        if list_processes(bundle):
            time.sleep(TIME_TO_STAY)
            stays = "yes" if list_processes(bundle) else "no"
            end_processes(bundle)
            return stays
        time.sleep(1)
    end_processes(bundle)
    return "no"


def look_at(bundle, origin, copies):
    row = Row(bundle.stem, origin)
    information = read_information(bundle)
    row.version = str(information.get("CFBundleShortVersionString", "?"))
    row.before, universal = measure(bundle)
    if universal == 0:
        return row
    program = bundle / "Contents" / "MacOS" / str(information.get("CFBundleExecutable", ""))
    row.kind = "universal" if program.is_file() and is_to_be_thinned(program) else "partly"
    if find_free() < row.before + LEAST_FREE_BESIDE_A_COPY:
        row.reason = "not copied: the disk is too full"
        return row
    row.checks["signature before"], failure_before = verify_signature(bundle)
    row.checks["gatekeeper before"], refusal_before = ask_gatekeeper(bundle)
    row.checks["ticket before"] = validate_ticket(bundle)
    requirement = read_requirement(bundle)
    copy = copies / bundle.name
    shutil.rmtree(copy, ignore_errors=True)
    try:
        thinned = run(["ditto", "--arch", ARCHITECTURE, bundle, copy], 300)
        if thinned.code != 0:
            row.reason = shorten(shorten(thinned.text, copy), bundle)
            return row
        os.sync()
        row.after, row.left_universal = measure(copy)
        row.checks["signature after"], failure = verify_signature(copy)
        row.checks["gatekeeper after"], refusal = ask_gatekeeper(copy)
        row.checks["requirement"] = meets(requirement, copy)
        row.checks["ticket after"] = validate_ticket(copy)
        before = failure_before or refusal_before
        row.reason = f"already before: {before}" if before else failure or refusal
        row.checks["starts before"] = start_once(bundle)
        if row.checks["starts before"] == "yes":
            row.checks["starts after"] = start_once(copy)
    finally:
        shutil.rmtree(copy, ignore_errors=True)
    return row


def list_bundles():
    bundles = [*APPLICATIONS.glob("*.app"), *APPLICATIONS.glob("*/*.app")]
    bundles = [bundle for bundle in bundles if ".app" not in bundle.parent.name]
    return {
        bundle
        for bundle in bundles
        if not bundle.is_symlink() and not bundle.name.startswith(LEFT_OUT)
    }


def write_size(size):
    return f"{size / 1_000_000:.0f}"


def describe_done(row):
    done = f"{row.name} {row.version} ({row.origin}): {row.kind}, {write_size(row.before)} MB"
    if row.after:
        done += f", {write_size(row.after)} MB after, {row.checks}"
    return f"{done} {row.reason}".strip()


def look_at_all(bundles, origin, copies, rows):
    for bundle in sorted(bundles):
        try:
            row = look_at(bundle, origin, copies)
        except Exception as error:
            row = Row(bundle.stem, origin, kind="not measured", reason=repr(error))
        rows.append(row)
        print(describe_done(row))


def list_casks():
    first = CASKS_WITH_ONE_DOWNLOAD[:CASKS_BEFORE_THE_ORDINARY_ONES]
    others = CASKS_WITH_ONE_DOWNLOAD[CASKS_BEFORE_THE_ORDINARY_ONES:]
    return first + CASKS_OF_AN_ORDINARY_MAC + others + CASKS_WITH_A_DOWNLOAD_FOR_EACH_ARCHITECTURE


def measure_casks(copies, rows, notes, started):
    for cask in list_casks():
        if time.monotonic() - started > LAST_START:
            notes.append(f"{cask}: not reached in time")
            continue
        free = find_free()
        if free < LEAST_FREE_TO_INSTALL:
            notes.append(f"{cask}: not installed, {free / GIGABYTE:.0f} GB are free")
            continue
        known = list_bundles()
        installed = run(["brew", "install", "--cask", cask], TIME_TO_INSTALL)
        new = list_bundles() - known
        if not new:
            lines = installed.text.splitlines() or ["no message"]
            notes.append(f"{cask}: nothing new, code {installed.code}: {lines[-1]}")
            continue
        look_at_all(new, cask, copies, rows)
        for bundle in new:
            end_processes(bundle)
        run(["brew", "uninstall", "--cask", "--force", cask], TIME_TO_CHECK)
        run(["brew", "cleanup", "--prune=all", "-s", cask], TIME_TO_CHECK)


def write_pair(row, name):
    before = row.checks.get(f"{name} before", "-")
    return f"{before} > {row.checks.get(f'{name} after', '-')}"


def sum_saved(rows):
    return write_size(sum(row.find_saved() for row in rows))


def write_table(rows):
    titles = [
        "application",
        "group",
        "version",
        "kind",
        "MB before",
        "MB after",
        "MB saved",
        "signature",
        "gatekeeper",
        "requirement",
        "ticket",
        "starts",
        "left",
        "first reason",
    ]
    lines = [titles]
    for row in rows:
        lines.append(
            [
                row.name,
                " + ".join(sorted(row.find_groups())) or row.origin,
                row.version[:16],
                row.kind,
                write_size(row.before),
                write_size(row.after) if row.after else "-",
                write_size(row.find_saved()) if row.after else "-",
                write_pair(row, "signature"),
                write_pair(row, "gatekeeper"),
                row.checks.get("requirement", "-"),
                write_pair(row, "ticket"),
                write_pair(row, "starts"),
                str(row.left_universal) if row.after else "-",
                row.reason,
            ]
        )
    widths = [max(len(line[place]) for line in lines) for place in range(len(titles))]
    padded = [[text.ljust(width) for text, width in zip(line, widths)] for line in lines]
    return "\n".join("  ".join(line).rstrip() for line in padded)


def write_share(part, whole):
    share = f" ({100 * part / whole:.0f} %)" if whole else ""
    return f"{part} of {whole}{share}"


def write_totals_of(kind, rows):
    thinned = [row for row in rows if row.after]
    fair = [row for row in thinned if row.was_right_before()]
    right = [row for row in fair if row.is_right_after()]
    signed = [row for row in fair if row.checks["signature after"] == "yes"]
    startable = [row for row in thinned if row.checks.get("starts before") == "yes"]
    largest = sorted(thinned, key=lambda row: row.before, reverse=True)[:LARGEST]
    largest_right = [row for row in largest if row in right]
    return [
        f"{kind}: {len(rows)}, thinned {len(thinned)}, right before {len(fair)}",
        f"  signature still right: {write_share(len(signed), len(fair))}",
        f"  signature and Gatekeeper still right: {write_share(len(right), len(fair))}",
        f"  MB saved by all: {sum_saved(thinned)}, by those still right: {sum_saved(right)}",
        f"  MB saved by the {len(largest)} largest: {sum_saved(largest)}, "
        f"by the {len(largest_right)} of them still right: {sum_saved(largest_right)}",
        f"  could be started without a person: {write_share(len(startable), len(thinned))}, "
        "still start: "
        + write_share(
            sum(row.checks.get("starts after") == "yes" for row in startable), len(startable)
        ),
    ]


def write_totals(title, rows):
    lines = [f"== {title}: {len(rows)} applications"]
    for kinds in (["universal"], ["partly"], ["universal", "partly"]):
        name = " and ".join(kinds)
        lines += write_totals_of(name, [row for row in rows if row.kind in kinds])
    others = [row for row in rows if row.kind == "one architecture"]
    lines.append(f"one architecture only: {len(others)}")
    lines.append(f"not measured: {sum(row.kind == 'not measured' for row in rows)}")
    return "\n".join(lines)


def write_report(rows, notes):
    parts = [SOURCE_OF_THE_LIST, write_table(rows)]
    for group in (HOMEBREW, ORDINARY):
        parts.append(write_totals(group, [row for row in rows if group in row.find_groups()]))
    parts.append(write_totals("both groups", [row for row in rows if row.find_groups()]))
    parts.append(write_totals("everything, with the image", rows))
    parts.append("\n".join(notes))
    return "\n\n".join(part for part in parts if part)


def describe_computer():
    for words in (
        ["sw_vers"],
        ["uname", "-m"],
        ["spctl", "--status"],
        ["df", "-h", "/"],
        ["brew", "--version"],
    ):
        print(run(words).text)


def main():
    if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        sys.exit("This script installs and removes applications, so it runs on a throwaway machine only")
    started = time.monotonic()
    describe_computer()
    if "disabled" in run(["spctl", "--status"]).text:
        print(run(["sudo", "-n", "spctl", "--global-enable"]).text)
        print(run(["spctl", "--status"]).text)
    copies = Path(os.environ["RUNNER_TEMP"]).resolve() / "copies"
    copies.mkdir()
    rows, notes = [], []
    try:
        look_at_all(list_bundles(), "image", copies, rows)
        measure_casks(copies, rows, notes, started)
    finally:
        report = write_report(rows, notes)
        print(f"\n{report}")
        summary = os.environ.get("GITHUB_STEP_SUMMARY")
        if summary:
            Path(summary).write_text(f"```\n{report}\n```\n", encoding="utf-8")
    if not any(row.after for row in rows):
        sys.exit("No application was thinned")


if __name__ == "__main__":
    main()
