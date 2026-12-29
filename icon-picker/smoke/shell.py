"""Drives the real window's shell: every setting surviving a restart, its place on the screen, a second launch, the themes, a
narrow window, the right-click entry and the file types under a test key, What's New, and the data moving next to the app and back.

    python smoke/shell.py <the built .exe> [--screenshots <folder>]

Takes about a minute, in a data folder of its own. The window opens several times; the mouse and the clipboard are left alone.
Explorer isn't restarted, only the question asked before it is checked.
"""

import ctypes
import json
import sys
import threading
from ctypes import wintypes
from pathlib import Path

from playwright.sync_api import Page, Playwright, sync_playwright

from app import TITLE, App, choose, drag, invoke, is_chosen, wait_for_script, wait_until

TIME_LIMIT = 180
VERSION = json.loads((Path(__file__).parents[1] / "package.json").read_text("utf-8"))["version"]
ENTRY = "IconPickerDev"
BESIDE_APP = "Keep Data Beside App"
MINIMIZE, NO_ACTIVATE = 6, 0x14
user32 = ctypes.WinDLL("user32")
user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
user32.FindWindowW.restype = wintypes.HWND
user32.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND, *[ctypes.c_int] * 4, wintypes.UINT]
user32.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
user32.ShowWindow.argtypes = [wintypes.HWND, ctypes.c_int]
user32.IsIconic.argtypes = user32.IsZoomed.argtypes = user32.IsWindowVisible.argtypes = [wintypes.HWND]


def window() -> int:
    wait_until(lambda: user32.IsWindowVisible(user32.FindWindowW(None, TITLE)), "the window to show")
    return user32.FindWindowW(None, TITLE)


def place() -> tuple[int, int, int, int]:
    rect = wintypes.RECT()
    user32.GetWindowRect(window(), ctypes.byref(rect))
    return rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top


def move_window(x: int, y: int, width: int, height: int) -> None:
    user32.SetWindowPos(window(), None, x, y, width, height, NO_ACTIVATE)


def settings(folder: Path) -> dict:
    return json.loads((folder / "settings.json").read_text("utf-8-sig"))


def close(app: App, page: Page) -> None:
    page.click("[aria-label=Close]", no_wait_after=True)
    app.wait_for_exit()


def background(page: Page) -> str:
    return page.evaluate("getComputedStyle(document.body).backgroundColor")


def check_right_click_entry(app: App, page: Page, playwright: Playwright, folder: Path) -> Page:
    """Turns the entry on, off and back from another copy, and runs what it says as Explorer would. Gives the page of the
    window it leaves open."""
    own = [f'"{app.program}" "%V"'] * 3
    entry = page.get_by_role("checkbox", name="Right-Click Entry")
    assert not entry.is_checked() and app.entry_commands(ENTRY) == [None] * 3
    entry.click()
    wait_until(lambda: app.entry_commands(ENTRY) == own, "the entry")
    entry.click()
    wait_until(lambda: app.entry_commands(ENTRY) == [None] * 3, "the entry to go")

    another = Path("C:\\Windows\\notepad.exe")
    app.write_entry(ENTRY, another)
    close(app, page)
    app.start()
    page = app.connect(playwright)
    page.click("[aria-label=Settings]")
    page.wait_for_selector(f"text=The entry opens another copy of Icon Picker: {another}")
    page.click("text=Use This Copy")
    wait_until(lambda: app.entry_commands(ENTRY) == own, "the entry to open this copy")

    # An empty space gives its folder too, so these are the three places. Explorer gives a drive with its separator.
    app.start(command=own[0].replace("%V", str(folder)))
    page.wait_for_selector(f"nav [aria-current] >> text={folder.name}")
    assert len(app.process_ids()) == 1
    close(app, page)
    app.write_entry(ENTRY, app.work / "Gone" / "IconPicker.exe")
    app.start(command=own[0].replace("%V", "C:\\"))
    page = app.connect(playwright)
    page.wait_for_selector("nav [aria-current] >> text=C:")
    assert app.entry_commands(ENTRY) == own, "an entry whose program is gone is repaired"
    print("right-click entry: turned on and off, taken from another copy, repaired; opens a folder and a drive")
    return page


def check_file_types(app: App, page: Page, playwright: Playwright, picture: Path, other: Path) -> Page:
    """Ticks and unticks the file types, and opens files as Explorer would. Gives the page of the window it leaves open."""
    own = f'"{app.program}" "%1"'
    command = lambda name: app.file_type_command(f"IconPickerDev.{name}")
    page.click("[aria-label=Settings]")
    svg, ico = (page.get_by_role("checkbox", name=name) for name in (".svg", ".ico"))
    svg.wait_for()
    assert not svg.is_checked() and not ico.is_checked() and command("Svg") is None
    ico.click()
    wait_until(lambda: command("Icon") == own, "the .ico files")
    svg.click()
    wait_until(lambda: command("Svg") == own, "the .svg files")
    ico.click()
    wait_until(lambda: command("Icon") is None, "the .ico files to be given back")
    assert settings(app.data)["FileTypes"] == [".svg"]

    source = lambda: invoke(page, "builder", place="myIcons")["source"]
    app.start(command=own.replace("%1", str(picture)))
    page.wait_for_selector("h1 >> text=My Icons")
    wait_until(lambda: source() == picture.stem, "the file in My Icons")
    assert len(app.process_ids()) == 1
    app.start(command=own.replace("%1", str(other)))
    page.wait_for_selector("text=Discard Your Changes to This Icon?")
    page.click("[role=alertdialog] >> text=Cancel")
    assert source() == picture.stem
    app.start(command=own.replace("%1", str(other)))
    page.click("[role=alertdialog] >> text='Discard'")
    wait_until(lambda: source() == other.stem, "the other file in My Icons")
    close(app, page)

    app.start(command=own.replace("%1", str(picture)))
    page = app.connect(playwright)
    page.wait_for_selector("h1 >> text=My Icons")
    wait_until(lambda: invoke(page, "builder", place="myIcons")["source"] == picture.stem, "the file the app starts with")
    page.click("[aria-label=Settings]")
    page.click("[role=alertdialog] >> text='Discard'")
    svg = page.get_by_role("checkbox", name=".svg")
    svg.wait_for()
    assert svg.is_checked()
    svg.click()
    wait_until(lambda: command("Svg") is None, "the .svg files to be given back")
    print("file types: ticked and given back; a file starts a new icon, asks before replacing one, and opens the app")
    return page


def main() -> None:
    program = Path(sys.argv[1]).resolve()
    screenshots = Path(sys.argv[sys.argv.index("--screenshots") + 1]) if "--screenshots" in sys.argv else None
    app = App(program)
    game, other = app.work / "Some Game", app.work / "Other Game with a Rather Long Name to Cut Short"
    picture = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="5" fill="#1e90ff"/></svg>'
    for folder in (game, other):
        folder.mkdir()
        (folder / "logo.svg").write_text(picture)
    app.data.mkdir()
    libraries = ["C:\\Somewhere"]
    # Without a version seen, the app takes these for an older version's settings and opens What's New over the window.
    made_up = {"Theme": "Dark", "Libraries": libraries, "LastSeenVersion": VERSION}
    (app.data / "settings.json").write_text(json.dumps(made_up))

    def shoot(page: Page, name: str) -> None:
        if screenshots:
            screenshots.mkdir(parents=True, exist_ok=True)
            page.mouse.move(0, 400)
            page.screenshot(path=screenshots / f"{name}.png")

    limit = threading.Timer(TIME_LIMIT, app.stop)
    limit.start()
    try:
        with sync_playwright() as playwright:
            app.start()
            page = app.connect(playwright)
            page.wait_for_selector("text=Pick Folder Icons")
            assert background(page) == "rgb(32, 32, 32)"
            shoot(page, "home-dark")
            page.click("[aria-label=Settings]")
            shoot(page, "settings-dark")
            choose(page, "Theme", "Light")
            choose(page, "Icon Target", "Link")
            assert background(page) == "rgb(243, 243, 243)"
            wait_until(lambda: settings(app.data)["IconTarget"] == "Link", "the settings to be saved")
            shoot(page, "settings-light")
            page.click("text=Home")
            shoot(page, "home-light")
            move_window(140, 120, 1500, 1000)
            before = place()
            close(app, page)
            saved = settings(app.data)
            assert (saved["Theme"], saved["Libraries"]) == ("Light", libraries), saved
            print("settings: saved, with what the window doesn't show yet left as it was")

            app.start(f'"{game}"')
            page = app.connect(playwright)
            page.click("main button >> text=Single")
            page.wait_for_selector("[role=option]")
            assert page.inner_text("nav [aria-current]") == "Some Game"
            assert background(page) == "rgb(243, 243, 243)" and place() == before, (place(), before)
            page.click("[aria-label=Settings]")
            assert is_chosen(page, "Icon Target", "Link")
            print("restart: theme, icon target and the window's place are back; a folder on the command line opens")

            app.start(f'"{other}"', debugged=False)
            page.wait_for_selector("nav [aria-current] >> text=Other Game")
            assert len(app.process_ids()) == 1
            page.click("[aria-label=Back]")
            page.wait_for_selector("h1 >> text=Settings")
            page.click("[aria-label=Back]")
            page.wait_for_selector("text=Pick Folder Icons")
            assert page.is_disabled("[aria-label=Back]")
            page.click("[aria-label=Settings]")
            user32.ShowWindow(window(), MINIMIZE)
            app.start(debugged=False)
            wait_until(lambda: not user32.IsIconic(window()), "the window to come back")
            wait_until(lambda: len(app.process_ids()) == 1, "the second copy to exit")
            assert page.is_visible("h1 >> text=Settings")
            app.start('"C:\\No Such Folder"', debugged=False)
            page.wait_for_selector("[role=alertdialog] >> text=Folder Not Found")
            shoot(page, "dialog-light")
            page.keyboard.press("Escape")
            page.wait_for_selector("[role=alertdialog]", state="detached")
            print("second launch: opens its folder here, brings the window back without one, and says when it's missing")

            choose(page, "Theme", "Windows")
            for scheme, color in (("dark", "rgb(32, 32, 32)"), ("light", "rgb(243, 243, 243)"), ("dark", "rgb(32, 32, 32)")):
                page.emulate_media(color_scheme=scheme)
                assert background(page) == color
            print("theme: follows the web view's mode while the setting is Windows'")

            drag(page, "enter", [other / "logo.svg"])
            page.wait_for_selector("text=Open a folder or My Icons to use this file as an icon")
            drag(page, "leave", [])
            page.wait_for_selector("text=Open a folder or My Icons to use this file as an icon", state="detached")
            drag(page, "enter", [game])
            page.wait_for_selector("text=Open in Icon Picker")
            shoot(page, "drag-folder-dark")
            drag(page, "drop", [game])
            page.wait_for_selector("nav [aria-current] >> text=Some Game")
            page.click("main button >> text=Single")
            page.wait_for_selector("[role=option]")
            drag(page, "enter", [other / "logo.svg"])
            page.wait_for_selector("text=Use as Icon")
            shoot(page, "drag-file-dark")
            drag(page, "drop", [other / "logo.svg"])
            page.wait_for_selector("[role=option] >> nth=1")
            print("drag: a folder opens anywhere, a file goes to the open folder, and elsewhere a line says what to do")

            # The least size the window lets itself be dragged to.
            scale = page.evaluate("devicePixelRatio")
            move_window(140, 120, round(760 * scale), round(540 * scale))
            wait_for_script(page, "innerWidth < 920", "the narrow window")
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
            shoot(page, "folder-narrow-dark")
            page.click("[aria-label=Settings]")
            shoot(page, "settings-narrow-dark")
            print("narrow window:", page.evaluate("[innerWidth, innerHeight]"))

            page = check_right_click_entry(app, page, playwright, game)
            pictures = app.work / "A First Picture.svg", app.work / "Another Picture.svg"
            for path in pictures:
                path.write_text(picture)
            page = check_file_types(app, page, playwright, *pictures)
            shoot(page, "file-types-dark")
            page.click("button >> text=What's New")
            page.wait_for_selector("[role=dialog]")
            shoot(page, "whats-new-dark")
            page.keyboard.press("Escape")
            page.wait_for_selector("[role=dialog]", state="detached")
            # A build has nowhere to look.
            assert not page.is_visible("text=Check for Updates")

            page.get_by_role("switch", name=BESIDE_APP).click()
            page.wait_for_selector("text=Restart to Move Data?")
            shoot(page, "move-question-dark")
            page.click("button >> text=Cancel")
            assert not page.get_by_role("switch", name=BESIDE_APP).is_checked()
            portable = app.program.parent / "data"
            for destination, source in ((portable, app.data), (app.data, portable)):
                page.get_by_role("switch", name=BESIDE_APP).click()
                first = app.process_ids()
                page.click("text=Restart & Move", no_wait_after=True)
                wait_until(lambda: app.process_ids() not in ([], first) and len(app.process_ids()) == 1, "the restart")
                page = app.connect(playwright)
                page.wait_for_selector("h1 >> text=Settings")
                assert page.get_by_role("switch", name=BESIDE_APP).is_checked() == (destination == portable)
                assert settings(destination)["Libraries"] == libraries and not source.exists()
                assert not page.is_visible("[role=alertdialog]")
                print("data:", "moved next to the app" if destination == portable else "moved back")

            page.click("button >> text=Restart")
            page.wait_for_selector("text=Restart Explorer?")
            page.click("text=Cancel")
            page.click("[aria-label=Maximize]")
            wait_until(lambda: user32.IsZoomed(window()), "the window to maximize")
            close(app, page)
            assert settings(app.data)["WindowPlacement"]["IsMaximized"] is True
            app.start()
            page = app.connect(playwright)
            wait_until(lambda: user32.IsZoomed(window()), "the window to open maximized")
            close(app, page)
            print("window: opens maximized again")
            assert not (app.data / "error.log").exists(), (app.data / "error.log").read_text()
    finally:
        limit.cancel()
        app.clean_up()


main()
