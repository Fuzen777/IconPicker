"""Drives the real window: an exe's own icon patched from Single, then restored, applied again and forgotten in Patched Apps.

    python smoke/patched_apps.py <the built .exe> [--elevate] [--screenshots <folder>]

Takes about a minute. Every exe it changes is a copy in the app's temporary folder, and so are the app's records of them. The
mouse and the clipboard are left alone. Explorer isn't restarted, only the question asked before it is checked. `--elevate`
also patches and restores an exe only administrators may change, which shows Windows' prompt unless this PC lets
administrators through without one.
"""

import contextlib
import hashlib
import json
import os
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

from playwright.sync_api import Locator, Page, sync_playwright

from app import App, drag, make_library, make_narrow, title, wait_for_script

TIME_LIMIT = 180
CREATE_SUSPENDED = 0x4
PICTURE = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="5" fill="{}"/></svg>'


def find_exe() -> Path:
    """An exe that is signed and has an icon. Only its copies are changed."""
    return Path(os.environ["ProgramFiles"]) / "dotnet" / "dotnet.exe"


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def make_game(folder: Path, *exes: str) -> Path:
    for exe in exes:
        (folder / exe).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(find_exe(), folder / exe)
    (folder / "logo.svg").write_text(PICTURE.format("#c62828"))
    return folder


class Checks:
    def __init__(self, app: App, page: Page, screenshots: Path | None) -> None:
        self.app, self.page, self.screenshots = app, page, screenshots
        self.original = digest(find_exe())

    def shoot(self, name: str) -> None:
        if self.screenshots:
            self.screenshots.mkdir(parents=True, exist_ok=True)
            wait_for_script(self.page, "[...document.images].every((picture) => picture.complete)", "the pictures")
            self.page.screenshot(path=self.screenshots / f"{name}.png")

    def shoot_looks(self, name: str) -> None:
        """In both themes, at the window's size as it is."""
        for theme in ("Dark", "Light"):
            self.page.evaluate("(theme) => { document.documentElement.dataset.theme = theme }", theme)
            self.shoot(f"{name}-{theme.lower()}")

    def button(self, name: str) -> Locator:
        return self.page.get_by_role("button", name=name, exact=True)

    def dialog(self) -> Locator:
        return self.page.get_by_role("dialog")

    def says(self, text: str, seconds: int = 30) -> None:
        self.page.get_by_text(text, exact=True).wait_for(timeout=seconds * 1000)

    def open(self, folder: Path, icon: str = "logo.svg") -> None:
        """Opens a game, and picks an icon by its name."""
        page = self.page
        drag(page, "drop", [folder])
        discard, opened = page.get_by_role("alertdialog").get_by_role("button", name="Discard"), title(page, folder)
        # The icon picked for the folder before was only given to its exe.
        discard.or_(opened).first.wait_for()
        if discard.is_visible():
            discard.click()
        opened.wait_for()
        page.wait_for_selector("main [aria-pressed=true]")
        page.click("main button >> text=Single")
        page.click(f"[role=option] >> text={icon}")

    def ask(self) -> Locator:
        self.button("Patch Exe Icon…").click()
        dialog = self.dialog()
        dialog.wait_for()
        self.page.wait_for_selector("[role=dialog] button[aria-busy=true]", state="detached")
        return dialog

    def patch(self, name: str, keeps_copy: bool = False, seconds: int = 30) -> None:
        dialog = self.ask()
        if keeps_copy:
            dialog.get_by_role("checkbox").check()
        self.button("Patch Exe").click()
        self.says(f"{name} patched", seconds)

    def visit(self) -> None:
        self.page.get_by_role("button", name="Home").click()
        self.page.get_by_role("button", name="Patched Apps").click()
        self.page.wait_for_selector("h1 >> text=Patched Apps")

    def card(self, name: str) -> Locator:
        return self.page.get_by_role("listitem").filter(has=self.page.get_by_role("heading", name=name, exact=True))

    def records(self) -> list[dict]:
        return json.loads((self.app.data / "Patched apps" / "patched.json").read_text("utf-8-sig"))

    def asking(self, game: Path) -> None:
        page = self.page
        self.open(game)
        page.locator("img").first.wait_for()
        dialog = self.ask()
        assert dialog.get_by_role("heading").inner_text() == "Patch Game.exe"
        exes = dialog.get_by_role("combobox")
        assert exes.locator("option").all_inner_texts() == ["Game.exe", "bin\\Server.exe"]
        assert dialog.get_by_text("Signed Exe").is_visible() and not dialog.get_by_role("checkbox").is_checked()
        assert page.evaluate("document.activeElement.textContent") == "Cancel"
        self.shoot_looks("dialog")
        exes.select_option(label="bin\\Server.exe")
        dialog.get_by_role("heading", name="Patch Server.exe").wait_for()
        page.keyboard.press("Escape")
        dialog.wait_for(state="detached")
        assert page.evaluate("document.activeElement.textContent") == "Patch Exe Icon…"
        page.click("[role=option] >> text=Server.exe")
        assert self.ask().get_by_role("heading").inner_text() == "Patch Server.exe"
        self.button("Cancel").click()
        assert digest(game / "Game.exe") == digest(game / "bin" / "Server.exe") == self.original
        print("dialog: starts with the likeliest exe, or the one the icon comes from, and cancelling changes nothing")

    def patching(self, game: Path) -> None:
        page, exe = self.page, game / "Game.exe"
        page.click("[role=option] >> text=logo.svg")
        tile = page.locator("[role=option]").filter(has_text="Game.exe").locator("img")
        picture = tile.get_attribute("src")
        self.patch("Game", keeps_copy=True)
        assert digest(exe) != self.original
        assert [file.name for file in game.iterdir() if "tmp" in file.name] == []
        assert tile.get_attribute("src") != picture
        self.shoot_looks("patched")
        self.button("Restart Explorer").click()
        page.get_by_role("alertdialog").get_by_text("Restart Explorer?").wait_for()
        self.button("Cancel").click()
        dialog = self.ask()
        assert dialog.get_by_text("Already patched").is_visible() and dialog.get_by_role("checkbox").count() == 0
        self.shoot("dialog-already-patched")
        page.keyboard.press("Escape")
        print("patch: the exe has the icon, its tile shows it, and Restart Explorer asks first")

    def restoring(self, game: Path) -> None:
        self.visit()
        card = self.card("Game")
        card.wait_for()
        assert "full copy kept" in card.inner_text() and self.button("Reapply").count() == 0
        self.button("Restore Original").click()
        self.says("Game restored")
        self.says("No Patched Apps")
        self.shoot_looks("empty")
        assert digest(game / "Game.exe") == self.original and self.records() == []
        self.button("Dismiss").click()
        print("restore: the exact original file is back, signature included")

    def updating(self, game: Path) -> None:
        exe = game / "Game.exe"
        self.open(game)
        self.patch("Game", keeps_copy=True)
        patched = digest(exe)
        shutil.copyfile(find_exe(), exe)
        self.visit()
        self.card("Game").get_by_text("Changed since patching").wait_for()
        assert self.button("Restore Original").is_disabled()
        picture = self.card("Game").locator("img").get_attribute("src")
        self.shoot("changed")
        self.button("Reapply").click()
        self.says("Game patched")
        self.card("Game").get_by_text("original icon saved").wait_for()
        assert digest(exe) == patched and self.card("Game").locator("img").get_attribute("src") != picture
        print("update: the exe takes its patched icon again, and the old version's full copy is gone")

    def running(self, game: Path) -> None:
        exe = game / "Game.exe"
        patched = digest(exe)
        # Never let run: being there is enough.
        process = subprocess.Popen([exe], creationflags=CREATE_SUSPENDED)
        try:
            self.button("Restore Original").click()
            self.says("Game is running")
            self.shoot("running")
            self.open(game)
            dialog = self.ask()
            assert dialog.get_by_text("Game.exe Is Running").is_visible()
            self.button("Patch Exe").click()
            self.says("Game is running")
            assert digest(exe) == patched and len(self.records()) == 1
        finally:
            process.kill()
            process.wait()
        self.button("Patch Exe Icon…").wait_for()
        self.patch("Game")
        print("running exe: left alone, and patched once it is closed")

    def refusing(self, packed: Path, online: Path) -> None:
        self.open(packed)
        dialog = self.ask()
        assert dialog.get_by_text("Can't Patch This Exe").is_visible() and self.button("Patch Exe").is_disabled()
        self.shoot("dialog-appended-data")
        self.page.keyboard.press("Escape")
        self.open(online)
        dialog = self.ask()
        assert dialog.get_by_text("Easy Anti-Cheat Found").is_visible()
        self.shoot_looks("dialog-anti-cheat")
        self.page.keyboard.press("Escape")
        print("dialog: an exe with data after its code can't be patched, and an anti-cheat is pointed out")

    def listing(self, folder: Path) -> None:
        """Several apps, one of each state, in both themes and both widths."""
        names = ("Changed Game", "Missing Game", "A Game with a Name So Long That It Can't Show Whole in a Narrow Window")
        for name in names:
            self.open(make_game(folder / name, f"{name}.exe"))
            self.patch(name, keeps_copy=name == names[2])
        shutil.copyfile(find_exe(), folder / names[0] / f"{names[0]}.exe")
        (folder / names[1] / f"{names[1]}.exe").unlink()
        self.visit()
        self.card(names[1]).get_by_text("The exe is gone").wait_for()
        assert self.page.get_by_text("Game is running", exact=True).count() == 0, "an old message is still there"
        assert self.page.get_by_role("listitem").count() == 4
        missing = self.card(names[1])
        assert all(missing.get_by_role("button", name=name).is_disabled() for name in ("Restore Original", "Open Folder"))
        self.shoot_looks("list")
        missing.get_by_role("button", name="Forget").click()
        self.page.get_by_role("alertdialog").get_by_text(f"Forget {names[1]}?").wait_for()
        self.shoot("forget")
        self.button("Cancel").click()
        assert len(self.records()) == 4
        listed = self.app.data / "Patched apps" / "patched.json"
        for is_held in (True, False):
            # A file open elsewhere can't be replaced.
            with listed.open("rb") if is_held else contextlib.nullcontext():
                missing.get_by_role("button", name="Forget").click()
                self.page.get_by_role("alertdialog").get_by_role("button", name="Forget").click()
                if is_held:
                    self.says(f"Couldn't forget {names[1]}")
                    assert self.page.get_by_role("alertdialog").count() == 0 and missing.is_visible()
        missing.wait_for(state="detached")
        assert len(self.records()) == 3
        assert len([entry for entry in (self.app.data / "Patched apps").iterdir() if entry.is_dir()]) == 3
        print("list: each state is shown, and forgetting asks first, then deletes what was saved")

    def elevated(self, locked: Path) -> None:
        exe = locked / "Locked.exe"
        original = digest(exe)
        self.open(locked, "Locked.exe")
        self.patch("Locked", keeps_copy=True, seconds=60)
        self.visit()
        self.card("Locked").get_by_role("button", name="Restore Original").click()
        self.says("Locked restored", 60)
        assert digest(exe) == original and [file.name for file in locked.iterdir()] == ["Locked.exe"]
        assert not any((self.app.data / "Jobs").glob("*")), "a job was left"
        print("protected folder: patched and restored through the elevated copy")

    def after_a_restart(self) -> None:
        self.page.get_by_role("button", name="Patched Apps").click()
        self.card("Changed Game").get_by_text("Changed since patching").wait_for()
        make_narrow(self.page)
        self.shoot_looks("list-narrow")
        self.open(self.app.work / "Game")
        self.ask()
        self.shoot("dialog-narrow")
        self.page.keyboard.press("Escape")
        print("restart: the list is back; nothing is cut off in a narrow window")


def main() -> None:
    program, elevate = Path(sys.argv[1]).resolve(), "--elevate" in sys.argv
    screenshots = Path(sys.argv[sys.argv.index("--screenshots") + 1]) if "--screenshots" in sys.argv else None
    app = App(program)
    library = make_library(app)
    game = make_game(app.work / "Game", "Game.exe", "bin/Server.exe")
    packed = make_game(app.work / "Packed", "Packed.exe")
    with (packed / "Packed.exe").open("ab") as file:
        file.write(b"data" * 4096)
    online = make_game(app.work / "Online", "Online.exe")
    (online / "EasyAntiCheat").mkdir()

    limit = threading.Timer(TIME_LIMIT, app.stop)
    limit.start()
    start = time.monotonic()
    try:
        with sync_playwright() as playwright:
            app.start()
            page = app.connect(playwright)
            page.wait_for_selector("text=Drop a Folder Here", timeout=15_000)
            checks = Checks(app, page, screenshots)
            try:
                checks.asking(game)
                checks.patching(game)
                checks.restoring(game)
                checks.updating(game)
                checks.running(game)
                checks.refusing(packed, online)
                checks.listing(app.work / "Library")
                if elevate:
                    checks.elevated(library / "Locked")
                page.click("[aria-label=Close]", no_wait_after=True)
                app.wait_for_exit()

                app.start()
                checks.page = app.connect(playwright)
                checks.after_a_restart()
                assert not (app.data / "error.log").exists(), (app.data / "error.log").read_text()
                print(f"took {time.monotonic() - start:.0f} s")
            except Exception:
                if screenshots and not checks.page.is_closed():
                    screenshots.mkdir(parents=True, exist_ok=True)
                    checks.page.screenshot(path=screenshots / "failure.png")
                raise
    finally:
        limit.cancel()
        # The elevated copy wrote the exe, so it belongs to the administrators: only its folder's rights let it be deleted.
        rights = f"{os.environ['USERNAME']}:(OI)(CI)F"
        subprocess.run(["icacls", str(library / "Locked"), "/grant", rights], capture_output=True, check=False)
        app.clean_up()


main()
