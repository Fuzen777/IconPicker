"""Patches, restores and patches again copies of the same exes with both apps' code, and compares the files byte for byte. Then
ends the Rust program at different moments while it patches the largest one.

    python comparison/compare_exes.py <the Rust program> <the current app's program> <a work folder> <an .ico> <exe>...

The exes given are only read: their copies, and what each app saves of them, go in the work folder, which has to be new or empty.
"""

import hashlib
import os
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

rust, current, icon = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(sys.argv[4]).resolve()
work = Path(sys.argv[3]).resolve()
PROGRAMS = {"rust": rust, "current": current}
ATTEMPTS = 40
OTHER = {"rust": "current", "current": "rust"}


def run(program: str, *arguments: object) -> str:
    result = subprocess.run([PROGRAMS[program], "exe", *map(str, arguments)], capture_output=True, text=True, timeout=120)
    # Rust adds Windows' message to a failure.
    return result.stdout.strip().split("(")[0] or f"error: {result.stderr.strip()[:200]}"


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def compare(number: int, exe: Path, kept: str) -> list[str]:
    """What differs, between the apps or from the original."""
    problems = []

    def expect(what: str, is_right: bool, details: object = "") -> None:
        if not is_right:
            problems.append(f"{what} {details}")

    original = digest(exe)
    copies, data, outcomes, patched = {}, {}, {}, {}
    for app in PROGRAMS:
        folder = work / f"{number}-{kept}" / app
        data[app], copies[app] = folder / "Data", folder / "App" / exe.name
        copies[app].parent.mkdir(parents=True)
        shutil.copyfile(exe, copies[app])
        outcomes[app] = run(app, "patch", data[app], copies[app], icon, kept)
        patched[app] = digest(copies[app])
    expect("patch outcomes differ:", outcomes["rust"] == outcomes["current"], outcomes)
    expect("patched files differ", patched["rust"] == patched["current"])
    if outcomes["rust"] != "Applied":
        expect("a refused exe changed", patched["rust"] == patched["current"] == original)
        return [*problems, f"not patched: {outcomes['rust']}"]
    expect("nothing was patched", patched["rust"] != original)

    # Each app applies the icon again from what the other saved, after an update brought the original back.
    for app in PROGRAMS:
        shutil.copyfile(exe, copies[app])
        os.utime(copies[app], (time.time() + 60,) * 2)
        outcome = run(OTHER[app], "reapply", data[app], copies[app])
        expect(f"{app}'s record isn't applied again by the other app:", outcome == "Applied", outcome)
        expect(f"{app}'s record applied again gives another file", digest(copies[app]) == patched[app])

    # And restores what the other patched.
    restored = {}
    for app in PROGRAMS:
        shutil.rmtree(data[app])
        shutil.copyfile(exe, copies[app])
        run(app, "patch", data[app], copies[app], icon, kept)
        outcome = run(OTHER[app], "restore", data[app], copies[app])
        expect(f"{app}'s patch isn't restored by the other app:", outcome == "Applied", outcome)
        restored[app] = digest(copies[app])
        left = [path.name for path in copies[app].parent.iterdir() if path != copies[app]]
        expect("files are left beside the exe:", not left, left)
    expect("restored files differ", restored["rust"] == restored["current"])
    if kept == "copy":
        expect("the restored file isn't the original", set(restored.values()) == {original})
    return problems


def interrupt(exe: Path) -> None:
    """Ends the Rust program at every moment of a patch. The exe has to be whole each time, and the next patch has to work."""
    folder = work / "interrupted"
    copy, data = folder / "App" / exe.name, folder / "Data"
    copy.parent.mkdir(parents=True)
    shutil.copyfile(exe, copy)
    start = time.monotonic()
    assert run("rust", "patch", data, copy, icon, "copy") == "Applied"
    duration = time.monotonic() - start
    whole = {digest(exe): "original", digest(copy): "patched"}
    found = {"original": 0, "patched": 0}
    for attempt in range(ATTEMPTS):
        shutil.rmtree(data, ignore_errors=True)
        shutil.copyfile(exe, copy)
        command = [rust, "exe", "patch", data, copy, icon, "copy"]
        process = subprocess.Popen(command, stdout=subprocess.DEVNULL)
        time.sleep(duration * (attempt + 1) / ATTEMPTS)
        process.kill()
        process.wait()
        state = whole.get(digest(copy))
        assert state, f"half an exe was left after {duration * (attempt + 1) / ATTEMPTS:.3f} s"
        found[state] += 1
    shutil.copyfile(exe, copy)
    assert run("rust", "patch", data, copy, icon, "copy") == "Applied"
    left = [path.name for path in copy.parent.iterdir() if path != copy]
    assert not any("iconpicker" in name for name in left), left
    print(f"interrupted {ATTEMPTS} times within {duration:.2f} s: always a whole exe, {found}; the next patch works")
    print(f"Windows' own temporary files left beside it: {len(left)}")


def main() -> None:
    if work.exists() and any(work.iterdir()):
        sys.exit("The work folder isn't empty.")
    exes = [Path(argument) for argument in sys.argv[5:]]
    jobs = [(number, exe, kept) for number, exe in enumerate(exes) for kept in ("copy", "icon")]
    with ThreadPoolExecutor(4) as pool:
        results = list(pool.map(lambda job: compare(*job), jobs))
    for (_, exe, kept), problems in zip(jobs, results):
        print(f"{exe.name} ({kept}):", "; ".join(problems) or "the same")
    interrupt(max(exes, key=lambda exe: exe.stat().st_size))


main()
