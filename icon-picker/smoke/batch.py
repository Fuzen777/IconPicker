"""Drives the real window through Batch and the libraries: rows, ticks, filters, icons set and removed, a search cancelled or
applied before its end, Deep Search, a drive, and several libraries as one list.

    python smoke/batch.py <the built .exe> [--elevate] [--screenshots <folder>] [--search <a real folder>]...

Takes about a minute and a half. Every icon is set or removed in test libraries inside a temporary folder, which is checked
before each time. C:\\ and the folders after `--search` are only searched. The clipboard is used for a moment: text on it is
put back, and with anything else there pasting isn't tried. `--elevate` also presses Retry as Admin, which shows Windows'
prompt unless this PC lets administrators through without one.
"""

import json
import os
import subprocess
import sys
import threading
import time
from pathlib import Path

from playwright.sync_api import Locator, Page, sync_playwright

from app import App, choose, drag, invoke, make_library, make_narrow, open_folder, title, wait_for_script, wait_until
from clipboard import paste_files, read_clipboard_text

TIME_LIMIT = 300
MANY, APPS_EACH = 1000, 12
GAME_IN_STEAM = r"Steam\steamapps\common\GameE"
CANCEL = "main button >> text=Cancel"

SCROLL = """async (pixelsPerSecond) => {
  const list = document.querySelector('[role=grid]');
  list.scrollTop = 0;
  const frames = [];
  let empty = 0;
  let last = await new Promise(requestAnimationFrame);
  const start = last;
  while (last - start < 3000) {
    const now = await new Promise(requestAnimationFrame);
    frames.push(now - last);
    const box = list.getBoundingClientRect();
    if (!document.elementFromPoint(box.left + 60, box.bottom - 30)?.closest('[data-row]')) empty += 1;
    list.scrollTop += (now - last) * pixelsPerSecond / 1000;
    last = now;
  }
  frames.sort((a, b) => a - b);
  const at = (share) => +frames[Math.floor(frames.length * share)].toFixed(1);
  return { framesPerSecond: +(frames.length / 3).toFixed(1), median: at(0.5), slowest1Percent: at(0.99),
    longest: at(0.9999), scrolled: Math.round(list.scrollTop), framesWithoutRows: empty,
    elementCount: document.querySelectorAll('*').length };
}"""


def make_many(folder: Path) -> None:
    """A library of many games with several apps each, so its search takes a few seconds. They share their files on the disk."""
    notepad = Path(r"C:\Windows\System32\notepad.exe").read_bytes()
    for app in range(APPS_EACH):
        shared = folder.parent / f"many-{app}.exe"
        shared.write_bytes(notepad)
        for number in range(MANY):
            game = folder / f"Game {number:04}"
            game.mkdir(parents=True, exist_ok=True)
            os.link(shared, game / (f"Game {number:04}.exe" if app == 0 else f"Tool {app}.exe"))


class Checks:
    def __init__(self, app: App, page: Page, library: Path, screenshots: Path | None) -> None:
        self.app, self.page, self.library, self.screenshots = app, page, library, screenshots

    def shoot(self, name: str) -> None:
        ready = "[...document.querySelectorAll('main img')].every((picture) => picture.complete)"
        wait_for_script(self.page, ready, "the pictures")
        self.page.wait_for_timeout(150)
        if self.screenshots:
            self.screenshots.mkdir(parents=True, exist_ok=True)
            self.page.screenshot(path=self.screenshots / f"batch-{name}.png")

    def folder(self) -> dict:
        return invoke(self.page, "current_folder")

    def rows(self) -> dict[str, dict]:
        return {row["name"]: row for row in self.folder()["batch"]["rows"]}

    def ticked(self) -> list[str]:
        return [name for name, row in self.rows().items() if row["isTicked"]]

    def row(self, name: str) -> Locator:
        return self.page.locator("[role=row]").filter(has=self.page.get_by_role("checkbox", name=name, exact=True))

    def wait_for_search(self, seconds: float = 60) -> None:
        wait_until(lambda: (batch := self.folder()["batch"]) and not batch["isSearching"] and not batch["isFindingRows"], "the search", seconds)
        self.page.wait_for_selector(CANCEL, state="detached")

    def check_targets(self) -> None:
        """Nothing outside the temporary folder may ever be changed."""
        work = self.app.work.resolve()
        batch = self.folder()["batch"]
        assert batch["rows"], "no rows"
        for row in batch["rows"]:
            assert Path(row["folder"]).resolve().is_relative_to(work), row["folder"]
        # A hidden row can't be changed, but the ones shown must be all there is to change.
        assert all(Path(folder).resolve().is_relative_to(work) for folder in self.folder()["folders"])

    def apply(self) -> None:
        self.check_targets()
        self.page.click("footer button >> text=/^Apply/")

    def remove(self, count: int) -> None:
        self.check_targets()
        self.page.click("footer button >> text=/^Remove Icons/")
        self.page.wait_for_selector(f"text=Remove {count} Icon{'' if count == 1 else 's'}?")
        self.page.click("[role=alertdialog] >> button >> text=Remove")

    def wait_until_idle(self) -> None:
        wait_until(lambda: not self.folder()["isBusy"], "the change", 60)

    def starting_rows(self) -> None:
        page = self.page
        open_folder(page, self.library)
        self.wait_for_search()
        rows = self.rows()
        expected = ["GameA", "GameB", "GameC", "Locked", "Shortcuts", "Steam", "Tools", "Updater", "Vectors", "Linked Game"]
        assert sorted(self.ticked()) == sorted(expected), self.ticked()
        assert rows["GameD"]["hasWorkingIcon"] and not rows["Empty"]["canTick"]
        page.wait_for_selector("text=12 folders · 1 already has an icon")
        page.wait_for_selector("text=Select a folder to see every icon")
        self.shoot("library")
        print("rows: every folder has its icon and its starting tick")

    def filters(self) -> None:
        page = self.page
        page.click("main button >> text=Only Pictures")
        page.wait_for_selector("text=12 folders · 1 already has an icon · 2 hidden")
        page.wait_for_selector("footer button >> text=Apply (8)")
        page.click("main button >> text=Already Set")
        page.click("main button >> text=No Match")
        page.wait_for_selector("text=4 hidden")
        self.shoot("filters")
        # Select All leaves the hidden rows' ticks alone.
        page.click("text=Select All")
        page.wait_for_selector("footer button >> text=Apply (0)")
        for name in ("Only Pictures", "Already Set", "No Match"):
            page.click(f"main button >> text={name}")
        page.wait_for_selector("footer button >> text=Apply (2)")
        assert sorted(self.ticked()) == ["GameC", "Vectors"], self.ticked()
        page.click("text=Select All")
        page.wait_for_selector("footer button >> text=Apply (0)")
        page.click("text=Select All")
        page.wait_for_selector("footer button >> text=Apply (11)")
        assert "GameD" in self.ticked()
        self.row("GameD").get_by_role("checkbox").click()
        page.wait_for_selector("footer button >> text=Apply (10)")
        print("filters: hidden rows aren't applied, keep their ticks, and Select All skips them")

    def remembered_filters(self) -> None:
        """The filters are the same in another folder, and an empty list can show what they hide."""
        page = self.page
        names = ("Already Set", "Only Pictures", "No Match")
        pressed = lambda: [page.locator(f"main button:has-text('{name}')").get_attribute("aria-pressed") for name in names]
        shown = page.locator("main button:has-text('No Match')").inner_text()
        assert shown.split() == ["No", "Match", "1"], shown
        for name in names:
            page.click(f"main button >> text={name}")
        folder = self.app.work / "Nothing"
        (folder / "Empty One").mkdir(parents=True)
        (folder / "Empty Two").mkdir()
        # The rows ticked by hand haven't been applied.
        drag(page, "drop", [folder])
        page.click("[role=alertdialog] button >> text=Discard")
        title(page, folder).wait_for()
        self.wait_for_search()
        page.wait_for_selector("text=Every Folder Is Hidden")
        assert pressed() == ["false"] * 3
        self.shoot("all-hidden")
        page.click("text=Show Hidden Folders")
        page.wait_for_selector("[role=row] >> text=Empty Two")
        assert pressed() == ["false"] * 3, "showing them changes no filter"
        saved = json.loads((self.app.data / "settings.json").read_text("utf-8-sig"))["BatchFilters"]
        assert saved == {"AlreadySet": False, "OnlyPictures": False, "NoMatch": False}, saved
        page.click("main button >> text=Only Pictures")
        page.wait_for_selector("text=Every Folder Is Hidden")
        for name in ("Already Set", "No Match"):
            page.click(f"main button >> text={name}")
        page.wait_for_selector("[role=row] >> text=Empty Two")
        open_folder(page, self.library)
        self.wait_for_search()
        print("filters: counted, kept in another folder, and hidden folders can be shown for now")

    def picking(self) -> None:
        page = self.page
        self.row("GameA").click()
        page.wait_for_selector("aside >> text=GameA.exe")
        assert self.row("GameA").get_attribute("aria-selected") == "true"
        page.keyboard.press("ArrowDown")
        page.wait_for_selector("aside >> text=GameB.exe")
        # Quick key presses stay in order.
        for _ in range(5):
            page.keyboard.press("ArrowDown")
        page.keyboard.press("ArrowUp")
        page.keyboard.press("Home")
        first = next(iter(self.rows()))
        page.wait_for_selector(f"aside >> text={first}")
        page.keyboard.press("Space")
        page.keyboard.press("End")
        page.wait_for_timeout(200)
        assert (first in self.ticked()) is False or first == "Empty", self.ticked()
        page.keyboard.press("Home")
        page.keyboard.press("Space")
        page.wait_for_timeout(200)

        picture = self.library / "GameC" / "cover.png"
        middle = lambda box: {"x": box["x"] + box["width"] / 2, "y": box["y"] + box["height"] / 2}
        self.row("Tools").scroll_into_view_if_needed()
        row = middle(self.row("Tools").bounding_box())
        drag(page, "enter", [picture], **row)
        page.wait_for_selector("[data-row] >> text=Use as Icon")
        self.shoot("drag-over-row")
        drag(page, "drop", [picture], **row)
        page.wait_for_selector("aside [role=option][aria-selected=true] >> text=cover.png")
        panel = middle(page.locator("aside").bounding_box())
        logo = self.library / "Vectors" / "logo.svg"
        drag(page, "enter", [logo], **panel)
        page.wait_for_selector("aside >> text=Use as Icon")
        self.shoot("drag-over-panel")
        drag(page, "drop", [logo], **panel)
        page.wait_for_selector("aside [role=option][aria-selected=true] >> text=logo.svg")
        drag(page, "enter", [logo], x=300, y=130)
        page.wait_for_selector("text=Drop this file on a folder to use it as its icon")
        drag(page, "leave", [])

        previous_text = read_clipboard_text()
        if previous_text is None:
            print("paste: NOT TESTED, the clipboard holds something that can't be put back")
        else:
            self.row("Steam").click()
            page.wait_for_selector("aside >> text=steam.exe")
            paste_files(page, [picture], previous_text)
            page.wait_for_selector("aside [role=option][aria-selected=true] >> text=cover.png")
            assert self.rows()["Steam"]["newIcon"]["origin"].endswith("cover.png")
            print("paste: a file goes to the selected row")
        self.shoot("picked")
        page.click("text=Deep Search")
        page.wait_for_selector("text=Discard the Icons You Picked?")
        page.keyboard.press("Escape")
        page.wait_for_selector("[role=alertdialog]", state="detached")
        assert not page.is_checked("text=Deep Search")
        print("side panel: click, arrows, drops on a row and on the panel, and leaving asks first")

    def divider(self) -> None:
        page = self.page
        divider = page.locator("[role=separator]")
        box = divider.bounding_box()
        page.mouse.move(box["x"] + 8, box["y"] + 50)
        page.mouse.down()
        page.mouse.move(box["x"] - 130, box["y"] + 50, steps=5)
        page.mouse.up()
        assert divider.get_attribute("aria-valuenow") == "576", divider.get_attribute("aria-valuenow")
        divider.dblclick()
        divider.press("ArrowRight")
        assert divider.get_attribute("aria-valuenow") == "304"
        saved = self.app.data / "settings.json"
        wait_until(lambda: json.loads(saved.read_text("utf-8-sig"))["PickerPanelWidth"] == 304, "the width to be saved")
        divider.dblclick()
        print("divider: dragged, moved with the arrows and saved")

    def applying(self, elevate: bool) -> None:
        page = self.page
        self.apply()
        page.wait_for_selector("text=Windows refused 1 folder")
        self.wait_until_idle()
        for name in ("GameA", r"GameB", "GameC", "Shortcuts", "Steam", "Tools", "Updater", "Vectors"):
            assert (self.library / name / "folder-icon.ico").is_file(), name
        assert (self.library.parent / "test-linked" / "LinkedGame" / "folder-icon.ico").is_file()
        assert not (self.library / "Locked" / "folder-icon.ico").exists()
        assert self.ticked() == ["Locked"]
        self.row("Locked").get_by_text("Needs admin rights").wait_for()
        page.evaluate("document.querySelector('[role=grid]').scrollTop = 0")
        self.shoot("applied")
        if elevate:
            self.check_targets()
            page.click("text=Retry as Admin")
            wait_until(lambda: (self.library / "Locked" / "folder-icon.ico").is_file(), "the elevated copy", 60)
            self.wait_until_idle()
            assert self.ticked() == []
        print("applying: the whole library, with the protected folder refused" + (" then set as administrator" if elevate else ""))

    def removing(self, elevate: bool) -> None:
        page = self.page
        if not elevate:
            self.row("Locked").get_by_role("checkbox").click()
        page.click("text=Select All")
        count = 11 if elevate else 10
        page.wait_for_selector(f"footer button >> text=Remove Icons ({count})")
        page.click("footer button >> text=/^Remove Icons/")
        page.wait_for_selector(f"text=Remove {count} Icons?")
        self.shoot("remove-dialog")
        page.click("[role=alertdialog] >> text=Cancel")
        assert (self.library / "GameA" / "folder-icon.ico").is_file()
        self.remove(count)
        page.wait_for_selector("text=Windows refused 1 folder" if elevate else "[data-row] >> text=Icon removed >> nth=0")
        self.wait_until_idle()
        for name in ("GameA", "GameB", "GameC", "Shortcuts", "Steam", "Tools", "Updater", "Vectors"):
            assert not (self.library / name / "folder-icon.ico").exists(), name
        # A hand-set icon goes too, and its file stays.
        assert not self.rows()["GameD"]["hasWorkingIcon"]
        assert (self.library.parent / "test-icons" / "custom.ico").is_file()
        if elevate:
            self.check_targets()
            page.click("text=Retry as Admin")
            wait_until(lambda: not (self.library / "Locked" / "folder-icon.ico").exists(), "the elevated copy", 60)
            self.wait_until_idle()
        else:
            # Refused before, it is still ticked by hand, which leaving would ask about.
            self.row("Locked").get_by_role("checkbox").click()
        page.wait_for_selector("text=12 folders · 0 already have an icon")
        print("removing: asks first, and every ticked folder gets the standard icon back")

    def deep_search(self) -> None:
        page = self.page
        # The rows picked by hand were applied and removed, so nothing is asked.
        page.click("text=Deep Search")
        page.wait_for_selector("label:has-text('Deep Search') input:checked")
        self.wait_for_search()
        names = list(self.rows())
        assert GAME_IN_STEAM in names and "Empty" not in names, names
        self.shoot("deep")
        page.click("[aria-label=Settings]")
        choose(page, "Icon Target", "Link")
        page.click("[aria-label=Back]")
        page.wait_for_selector("[role=gridcell][aria-label^='This link will break']")
        self.shoot("link")
        page.click("[aria-label=Settings]")
        choose(page, "Icon Target", "Copy")
        page.click("[aria-label=Back]")
        page.wait_for_selector("[role=gridcell][aria-label^='This link will break']", state="detached")
        page.click("main button >> text=Single")
        page.wait_for_selector("text=Current Icon")
        assert page.locator("text=Deep Search").count() == 0
        page.click("main button >> text=Batch")
        self.wait_for_search()
        print("deep search:", ", ".join(names))

    def cancelling(self, many: Path) -> None:
        page = self.page
        open_folder(page, many)
        page.wait_for_selector(CANCEL)
        wait_until(lambda: self.folder()["batch"]["searchedCount"] > 0, "a searched row")
        self.shoot("searching")
        # Applying doesn't wait for the search.
        self.apply()
        page.wait_for_selector("[role=status] >> text=/icons? set/i")
        during = self.folder()["batch"]
        page.click(CANCEL)
        self.wait_for_search()
        self.wait_until_idle()
        batch = self.folder()["batch"]
        assert batch["isCancelled"] and 0 < batch["searchedCount"] < MANY, batch["searchedCount"]
        applied = sum((folder / "folder-icon.ico").exists() for folder in many.iterdir())
        assert applied > 0
        page.evaluate("document.querySelector('[role=grid]').scrollTop = 1e9")
        page.wait_for_selector("text=Not searched")
        self.shoot("cancelled")
        state = "still searching" if during["isSearching"] else "ALREADY DONE SEARCHING"
        print(f"cancelling: {applied} icons set while {state}, then stopped after {batch['searchedCount']} of {MANY}")

    def many_rows(self, many: Path) -> None:
        page = self.page
        start = time.monotonic()
        page.click("text=Deep Search")
        page.wait_for_selector("label:has-text('Deep Search') input:checked")
        page.click("text=Deep Search")
        page.wait_for_selector("[data-row]")
        print("scrolling during the search:", json.dumps(page.evaluate(SCROLL, 3000)))
        self.wait_for_search()
        print(f"many rows: {MANY} searched, {time.monotonic() - start:.1f} s with the scrolling")
        for speed in (1500, 12000):
            print(f"scrolling at {speed} px/s:", json.dumps(page.evaluate(SCROLL, speed)))
        # The rows drawn settle after the scroll, and the same one has to be ticked and looked at.
        page.wait_for_timeout(300)
        times = page.evaluate("""async () => {
          const times = [];
          for (let index = 0; index < 10; index += 1) {
            const box = document.querySelectorAll('[data-row] input')[2];
            const before = box.checked, start = performance.now();
            box.click();
            while (box.checked === before && performance.now() - start < 2000) await new Promise(requestAnimationFrame);
            times.push(Math.round(performance.now() - start));
          }
          return times;
        }""")
        assert max(times) < 1000, times
        print("ticking a row, in ms:", times)

    def drive(self) -> None:
        page = self.page
        # Rows ticked by hand would be lost.
        drag(page, "drop", [Path("C:\\")])
        page.click("[role=alertdialog] button >> text=Discard")
        title(page, Path("C:\\")).wait_for()
        page.wait_for_selector(CANCEL)
        assert page.is_checked("label:has-text('Deep Search') input") and page.is_disabled("main button >> text=Single")
        self.shoot("drive-finding")
        page.click(CANCEL)
        page.wait_for_selector(CANCEL, state="detached")
        batch = self.folder()["batch"]
        assert batch["isCancelled"]
        self.shoot("drive-cancelled")
        print("drive: Deep Search from the start, no Single, and cancelled")

    def libraries(self, second: Path, missing: Path) -> None:
        page = self.page
        for folder in (self.library, second, missing):
            open_folder(page, folder)
            page.click("main button >> text=Library")
            page.wait_for_selector("main button[aria-pressed=true] >> text=Library")
        # Another folder first: the open one can't go while its search runs in it.
        open_folder(page, self.library)
        self.wait_for_search()
        missing.rename(missing.with_name("Moved Away"))
        page.click("nav >> text=Home")
        page.wait_for_selector("main li >> text=Not found")
        assert page.locator("main li").count() == 3
        assert page.locator("main li button").count() == 2
        self.shoot("home")
        print("libraries: added from a folder's page and listed on Home, with the missing one marked")

    def after_a_restart(self, second: Path, missing: Path) -> None:
        page = self.page
        page.wait_for_selector("main li")
        assert page.locator("main li").count() == 3
        page.click("text=Rescan All")
        page.wait_for_selector("h1 >> text=All Libraries (2)")
        self.wait_for_search()
        folder = self.folder()
        assert sorted(folder["folders"]) == sorted([str(self.library), str(second)]), folder["folders"]
        assert page.locator("[role=grid] h2").count() >= 1 and page.locator("main button >> text=Single").count() == 0
        self.shoot("all-libraries")
        page.click("text=Deep Search")
        self.wait_for_search()
        assert len(self.folder()["folders"]) == 2 and GAME_IN_STEAM in self.rows()
        page.click("nav >> text=Home")
        page.get_by_role("button", name=f"Rescan: {second}", exact=True).click()
        title(page, second).wait_for()
        self.wait_for_search()
        assert page.is_visible("main button[aria-pressed=true] >> text=Library")
        page.click("[aria-label=Settings]")
        page.get_by_role("button", name=f"Remove: {missing}", exact=True).click()
        wait_until(lambda: page.locator("main li").count() == 2, "the library to go")
        self.shoot("settings")
        saved = json.loads((self.app.data / "settings.json").read_text("utf-8-sig"))["Libraries"]
        assert sorted(saved) == sorted([str(self.library), str(second)]), saved
        print("libraries: kept after a restart, rescanned together and alone, and removed in Settings")

    def looks(self) -> None:
        page = self.page
        choose(page, "Theme", "Light")
        open_folder(page, self.library)
        self.wait_for_search()
        self.row("GameB").click()
        page.wait_for_selector("aside [role=option]")
        self.shoot("light")
        make_narrow(page)
        # The icons scroll inside their panel instead of running over the buttons under it.
        panel, grid = (page.locator(part).bounding_box() for part in ("aside", "aside [data-scroller]"))
        assert grid["y"] + grid["height"] <= panel["y"] + panel["height"], (panel, grid)
        self.shoot("narrow-light")
        page.emulate_media(color_scheme="dark")
        page.click("[aria-label=Settings]")
        choose(page, "Theme", "Dark")
        page.click("[aria-label=Back]")
        self.shoot("narrow-dark")
        print("looks: light, dark and narrow")

    def real_folder(self, folder: Path) -> None:
        """Only searched."""
        page = self.page
        start = time.monotonic()
        open_folder(page, folder)
        page.wait_for_selector("main button[aria-pressed=true]")
        if self.folder()["mode"] == "single":
            page.click("main button >> text=Batch")
        self.wait_for_search(120)
        batch = self.folder()["batch"]
        self.shoot(f"real-{folder.name or folder.drive[0]}")
        print(f"searched only: {batch['count']} rows, {batch['applyCount']} ticked, {time.monotonic() - start:.1f} s")


def main() -> None:
    arguments = sys.argv[1:]
    program, elevate = Path(arguments[0]).resolve(), "--elevate" in arguments
    screenshots = Path(arguments[arguments.index("--screenshots") + 1]) if "--screenshots" in arguments else None
    real_folders = [Path(arguments[index + 1]) for index, argument in enumerate(arguments) if argument == "--search"]
    app = App(program)
    library = make_library(app)
    many, second, missing = (app.work / name for name in ("Many Games", r"Second\Games", "Old Library"))
    make_many(many)
    for folder in (second, missing):
        (folder / "Notepad").mkdir(parents=True)
        os.link(app.work / "many-0.exe", folder / "Notepad" / "Notepad.exe")

    limit = threading.Timer(TIME_LIMIT, app.stop)
    limit.start()
    try:
        with sync_playwright() as playwright:
            app.start()
            page = app.connect(playwright)
            page.wait_for_selector("text=Drop a Folder Here", timeout=15_000)
            checks = Checks(app, page, library, screenshots)
            try:
                checks.starting_rows()
                checks.filters()
                checks.remembered_filters()
                checks.picking()
                checks.divider()
                checks.applying(elevate)
                checks.removing(elevate)
                checks.deep_search()
                checks.cancelling(many)
                checks.many_rows(many)
                checks.drive()
                checks.libraries(second, missing)
                page.click("[aria-label=Close]", no_wait_after=True)
                app.wait_for_exit()

                app.start()
                checks.page = page = app.connect(playwright)
                checks.after_a_restart(second, missing)
                for folder in real_folders:
                    checks.real_folder(folder)
                    page.click("[aria-label=Settings]")
                page.click("[aria-label=Settings]")
                checks.looks()
                assert not (app.data / "error.log").exists(), (app.data / "error.log").read_text()
            except Exception:
                if screenshots and not checks.page.is_closed():
                    screenshots.mkdir(parents=True, exist_ok=True)
                    checks.page.screenshot(path=screenshots / "failure.png")
                raise
    finally:
        limit.cancel()
        subprocess.run(["icacls", str(library / "Locked"), "/reset", "/T"], capture_output=True, check=False)
        app.clean_up()


main()
