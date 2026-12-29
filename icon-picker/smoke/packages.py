"""Tests a release's packages with a product of its own, "Icon Picker Test": installing and uninstalling, and a portable copy
that replaces v0.4.0.

    python smoke/packages.py <a folder outside the repository> [--previous <a folder with v0.4.0>] [--screenshots <folder>]

The first run builds the packages there, which takes several minutes; later ones reuse them and take about a minute. Delete the
folder afterwards. Right-click entries go to a test key, and everything installed is removed again. v0.4.0 is only read: its
program is copied, never its data.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import zipfile
from pathlib import Path

from playwright.sync_api import Page, Playwright, sync_playwright

from app import App, choose, delete_registry_key, is_chosen, powershell, wait_until

TIME_LIMIT = 200
VERSION = "0.4.1"
NAME, ENTRY, PRODUCT_KEY = "Icon Picker Test", "IconPickerTest", "Software\\Fuzen777\\Icon Picker Test"
UNINSTALL_KEY = f"Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{NAME}"
LOCAL = Path(os.environ["LOCALAPPDATA"])
INSTALLED, DATA = LOCAL / "Programs" / NAME, LOCAL / NAME
ROOT = Path(__file__).parents[2]


def build(folder: Path) -> None:
    if (folder / f"IconPicker-{VERSION}-portable.zip").exists():
        return
    settings = folder / "test.json"
    identifier = "io.github.fuzen777.icon-picker-test"
    # The updater's own files are signed with a key only the release workflow has.
    unsigned = {"createUpdaterArtifacts": False}
    settings.write_text(json.dumps({"productName": NAME, "version": VERSION, "identifier": identifier, "bundle": unsigned}))
    command = ["pwsh", "-NoProfile", "-File", ROOT / "Scripts" / "Package-App.ps1", "-OutputFolder", folder]
    subprocess.run([*command, "-TestConfig", settings], check=True)


class TestCopy(App):
    """A copy of the test product where it really is, whose data goes where the product's name says."""

    def __init__(self, program: Path, work: Path) -> None:
        self.work, self.program, self.data = work, program, None
        self.classes_key = f"Software\\Icon Picker {work.name}"

    def run(self, command: str) -> None:
        """Runs an installer or uninstaller to its end, outside the terminal's own view of AppData."""
        done = self.work / "done.txt"
        done.unlink(missing_ok=True)
        script = self.work / "run.cmd"
        script.write_text(f'@set ICON_PICKER_CLASSES_KEY={self.classes_key}\n@{command}\n@>"{done}" echo %errorlevel%\n')
        self.start(command=f'call "{script}"', debugged=False)
        wait_until(lambda: done.exists() and done.read_text().strip(), command, 90)
        assert done.read_text().strip() == "0", (command, done.read_text())


def version_of(program: Path) -> str:
    return powershell(f"(Get-Item -LiteralPath '{program}').VersionInfo.ProductVersion")


def shortcuts() -> list[str]:
    folders = "([Environment]::GetFolderPath('Desktop')), ([Environment]::GetFolderPath('StartMenu'))"
    return powershell(f"Get-ChildItem {folders} -Recurse -Filter '{NAME}*.lnk' | % FullName; exit 0").splitlines()


def close(app: App, page: Page) -> None:
    page.click("[aria-label=Close]", no_wait_after=True)
    app.wait_for_exit()


def check_installer(app: TestCopy, playwright: Playwright, setup: Path, shoot) -> None:
    # The portable copy's entry, which would be another copy's here.
    delete_registry_key(app.classes_key)
    # The folder of the data, which the installer must not take even when told to.
    app.run(f'start "" /wait "{setup}" /S /D={DATA}')
    assert version_of(app.program) == VERSION and not DATA.exists()
    assert len(shortcuts()) == 2, shortcuts()
    print("installer: goes to Programs, away from the data")

    app.start()
    page = app.connect(playwright)
    page.click("[aria-label=Settings]")
    page.get_by_role("checkbox", name="Right-Click Entry").click()
    choose(page, "Theme", "Dark")
    page.get_by_role("checkbox", name=".ico").click()
    file_type, opens = "IconPickerTest.Icon", f'"{app.program}" "%1"'
    wait_until(lambda: app.file_type_command(file_type) == opens, "the .ico files")
    own = [f'"{app.program}" "%V"'] * 3
    wait_until(lambda: app.entry_commands(ENTRY) == own, "the entry")
    wait_until(lambda: (INSTALLED / "desktop.ini").exists(), "the folder's icon")
    shoot(page, "settings-installed")
    close(app, page)

    # The same version again, as a newer one run by hand would.
    app.run(f'start "" /wait "{setup}" /S')
    assert app.entry_commands(ENTRY) == own and (INSTALLED / "desktop.ini").exists()
    app.start()
    page = app.connect(playwright)
    page.click("[aria-label=Settings]")
    assert is_chosen(page, "Theme", "Dark")
    assert app.file_type_command(file_type) == opens, "a ticked file type is registered again"
    close(app, page)
    print("installed over itself: settings, entry and the folder's icon are kept")

    uninstall = f'start "" /wait "{INSTALLED / "uninstall.exe"}" /S _?={INSTALLED}'
    app.run(uninstall)
    assert app.entry_commands(ENTRY) == [None] * 3 and not shortcuts()
    assert app.file_type_command(file_type) is None
    assert not app.program.exists() and (DATA / "settings.json").exists()
    # Run from its own folder, an uninstaller can't delete itself.
    left = [path.name for path in INSTALLED.iterdir()] if INSTALLED.exists() else []
    assert left in ([], ["uninstall.exe"]), left
    print("uninstaller: takes the app, its shortcuts, the entry and the file types, and keeps the data")

    app.run(f'start "" /wait "{setup}" /S')
    assert app.entry_commands(ENTRY) == own
    app.run(uninstall)
    assert app.entry_commands(ENTRY) == [None] * 3
    print("installed again: the entry that was on is back")


def check_portable(app: TestCopy, playwright: Playwright, archive_file: Path, shoot) -> None:
    root = app.program.parent
    data = root / "Data"
    data.mkdir()
    made_up = {"Theme": "Dark", "Libraries": ["C:\\Somewhere"]}
    (data / "settings.json").write_text(json.dumps(made_up))
    app.write_entry(ENTRY, root / "lib" / "IconPicker.exe")
    with zipfile.ZipFile(archive_file) as archive:
        archive.extractall(root.parent)

    app.start()
    page = app.connect(playwright)
    page.wait_for_selector("text=Pick Folder Icons")
    assert app.entry_commands(ENTRY) == [f'"{app.program}" "%V"'] * 3
    wait_until(lambda: not (root / "lib").exists(), "the old version to be cleared away")
    assert json.loads((data / "settings.json").read_text("utf-8-sig"))["Libraries"] == made_up["Libraries"]
    close(app, page)
    print("portable copy: replaced v0.4.0 and its lib folder, kept the data, repaired the entry")

    (data / "settings.json").write_text(json.dumps(made_up | {"LastSeenVersion": "0.3.0"}))
    app.start()
    page = app.connect(playwright)
    page.wait_for_selector("[role=dialog]")
    shoot(page, "whats-new")
    # Typed for another window, as this one opens in front of it.
    for key in ("Space", "Enter"):
        page.keyboard.press(key)
    page.wait_for_timeout(300)
    assert page.is_visible("[role=dialog]"), "typing closed What's New"
    page.keyboard.press("Escape")
    page.wait_for_selector("[role=dialog]", state="detached")
    wait_until(lambda: f'"LastSeenVersion": "{VERSION}"' in (data / "settings.json").read_text("utf-8-sig"), "the changes seen")
    close(app, page)
    kept = {".meta.json", "data", "IconPicker.exe", "LICENSE.txt", "THIRD-PARTY-NOTICES.md", "desktop.ini", "folder-icon.ico"}
    assert {path.name for path in root.iterdir()} <= kept, list(root.iterdir())
    print("what's new: opens once after an update, and stays open under someone typing")


def main() -> None:
    def option(name: str) -> Path | None:
        return Path(sys.argv[sys.argv.index(name) + 1]).resolve() if name in sys.argv else None

    packages, previous, screenshots = Path(sys.argv[1]).resolve(), option("--previous"), option("--screenshots")
    assert not packages.is_relative_to(ROOT), "the packages must stay out of the repository"
    for taken in (INSTALLED, DATA):
        assert not taken.exists(), f"{taken} is left from an earlier run: look inside, then delete it"
    packages.mkdir(parents=True, exist_ok=True)
    build(packages)

    def shoot(page: Page, name: str) -> None:
        if screenshots:
            screenshots.mkdir(parents=True, exist_ok=True)
            page.wait_for_timeout(700)
            page.screenshot(path=screenshots / f"{name}.png")

    work = Path(tempfile.mkdtemp(prefix="smoke-", dir=packages))
    portable = work / "Icon Picker"
    if previous:
        shutil.copytree(previous, portable, ignore=lambda folder, _: ["Data"] if Path(folder) == previous else [])
    else:
        (portable / "lib").mkdir(parents=True)
        for file in ("IconPicker.exe", "IconPicker.Core.dll"):
            (portable / "lib" / file).touch()
    installed_app, portable_app = TestCopy(INSTALLED / "IconPicker.exe", work), TestCopy(portable / "IconPicker.exe", work)
    limit = threading.Timer(TIME_LIMIT, lambda: (installed_app.stop(), portable_app.stop()))
    limit.start()
    try:
        with sync_playwright() as playwright:
            check_portable(portable_app, playwright, packages / f"IconPicker-{VERSION}-portable.zip", shoot)
            check_installer(installed_app, playwright, packages / f"IconPicker-{VERSION}-setup.exe", shoot)
    finally:
        limit.cancel()
        installed_app.stop()
        if (INSTALLED / "uninstall.exe").exists() and installed_app.program.exists():
            installed_app.run(f'start "" /wait "{INSTALLED / "uninstall.exe"}" /S _?={INSTALLED}')
        for folder in (INSTALLED, DATA, LOCAL / "io.github.fuzen777.icon-picker-test"):
            if folder.exists():
                installed_app.run(f'attrib -R "{folder}" & rmdir /S /Q "{folder}"')
        for key in (PRODUCT_KEY, UNINSTALL_KEY):
            delete_registry_key(key)
        portable_app.clean_up()


main()
