"""Drives the real window: a folder's page from opening it to its icon being set, removed and set again as administrator.

    python smoke/window.py <the built .exe> <a folder with many icons> [--elevate] [--drop] [--screenshots <folder>]

Takes about a minute and a half, on a test library of its own; the folder with many icons is only searched. The window
opens twice. The clipboard is used for a moment: text on it is put back, and with anything else there pasting isn't
tried. `--elevate` also presses Retry as Admin, which shows Windows' prompt unless this PC lets administrators through
without one. `--drop` drags a file onto the window with the real mouse, once nobody has used the PC for 45 seconds
(drop.ps1).
"""

import ctypes
import json
import struct
import subprocess
import sys
import threading
import time
from ctypes import wintypes
from pathlib import Path

from playwright.sync_api import Locator, Page, sync_playwright

from app import App, drag, invoke, wait_until

TIME_LIMIT = 240
DROP_TIME_LIMIT = 480

CF_UNICODETEXT, CF_HDROP, GMEM_MOVEABLE = 13, 15, 2
WM_SETTEXT, WM_CLOSE, WM_COMMAND, IDOK, IDCANCEL, GW_OWNER = 0x0C, 0x10, 0x111, 1, 2, 4
user32, kernel32 = ctypes.WinDLL("user32"), ctypes.WinDLL("kernel32")
kernel32.GlobalAlloc.restype = kernel32.GlobalLock.restype = user32.GetClipboardData.restype = ctypes.c_void_p
kernel32.GlobalAlloc.argtypes = [wintypes.UINT, ctypes.c_size_t]
kernel32.GlobalLock.argtypes = kernel32.GlobalUnlock.argtypes = [ctypes.c_void_p]
EnumerateWindow = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
user32.EnumWindows.argtypes = [EnumerateWindow, wintypes.LPARAM]
user32.EnumChildWindows.argtypes = [wintypes.HWND, EnumerateWindow, wintypes.LPARAM]
user32.GetClassNameW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
user32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
user32.GetWindow.restype = wintypes.HWND
user32.GetWindow.argtypes = [wintypes.HWND, wintypes.UINT]
user32.IsWindowVisible.argtypes = [wintypes.HWND]
user32.SendMessageW.argtypes = user32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, ctypes.c_size_t, ctypes.c_void_p]
user32.SetClipboardData.argtypes = [wintypes.UINT, ctypes.c_void_p]


def open_clipboard() -> None:
    for _ in range(20):
        if user32.OpenClipboard(None):
            return
        time.sleep(0.02)
    raise RuntimeError("the clipboard is busy")


def read_clipboard_text() -> str | None:
    """The text on the clipboard, "" when it is empty, or None when something else is there."""
    if user32.CountClipboardFormats() == 0:
        return ""
    if not user32.IsClipboardFormatAvailable(CF_UNICODETEXT) or user32.IsClipboardFormatAvailable(CF_HDROP):
        return None
    open_clipboard()
    try:
        return ctypes.wstring_at(kernel32.GlobalLock(user32.GetClipboardData(CF_UNICODETEXT)))
    finally:
        user32.CloseClipboard()


def write_clipboard(clipboard_format: int, data: bytes) -> None:
    open_clipboard()
    try:
        user32.EmptyClipboard()
        if data:
            memory = kernel32.GlobalAlloc(GMEM_MOVEABLE, len(data))
            ctypes.memmove(kernel32.GlobalLock(memory), data, len(data))
            kernel32.GlobalUnlock(memory)
            user32.SetClipboardData(clipboard_format, memory)
    finally:
        user32.CloseClipboard()


def paste(page: Page, clipboard_format: int, data: bytes, previous_text: str) -> None:
    """Copies something and presses Ctrl+V, then puts the clipboard's text back."""
    write_clipboard(clipboard_format, data)
    try:
        page.keyboard.press("Control+KeyV")
        page.wait_for_timeout(300)
    finally:
        write_clipboard(CF_UNICODETEXT, f"{previous_text}\0".encode("utf-16-le") if previous_text else b"")


def paste_files(page: Page, paths: list[Path], previous_text: str) -> None:
    """As Explorer copies them."""
    names = "".join(f"{path}\0" for path in paths) + "\0"
    paste(page, CF_HDROP, struct.pack("<IiiII", 20, 0, 0, 0, 1) + names.encode("utf-16-le"), previous_text)


def windows_of(enumerate_windows, *arguments) -> list[int]:
    found: list[int] = []
    enumerate_windows(*arguments, EnumerateWindow(lambda window, _: found.append(window) or True), 0)
    return found


def class_of(window: int) -> str:
    name = ctypes.create_unicode_buffer(64)
    user32.GetClassNameW(window, name, 64)
    return name.value


def process_of(window: int | None) -> int:
    process_id = wintypes.DWORD()
    user32.GetWindowThreadProcessId(window, ctypes.byref(process_id))
    return process_id.value


def answer_file_window(app: App, path: Path | None) -> bool:
    """Types a path in Windows' own window for choosing a file and confirms it, or cancels it, without the keyboard. When a
    file manager shows its own window instead, only cancels it, and gives False."""
    process_ids = app.process_ids()
    found: list[int] = []

    def is_open() -> bool:
        for window in windows_of(user32.EnumWindows):
            if user32.IsWindowVisible(window) and process_of(user32.GetWindow(window, GW_OWNER)) in process_ids:
                found[:] = [window]
        return bool(found)

    wait_until(is_open, "the window for choosing a file")
    time.sleep(0.5)
    window = found[0]
    if class_of(window) != "#32770":
        user32.PostMessageW(window, WM_CLOSE, 0, None)
        return False
    if path is not None:
        edits = [child for child in windows_of(user32.EnumChildWindows, window) if class_of(child) == "Edit"]
        user32.SendMessageW(edits[0], WM_SETTEXT, 0, ctypes.c_wchar_p(str(path)))
    user32.PostMessageW(window, WM_COMMAND, IDOK if path is not None else IDCANCEL, None)
    return True


def heading(page: Page, text: str) -> None:
    page.wait_for_selector(f'h2 >> text="{text}"')


def title(page: Page, folder: Path) -> Locator:
    return page.get_by_role("heading", name=str(folder), exact=True)


def open_folder(page: Page, folder: Path) -> None:
    drag(page, "drop", [folder])
    title(page, folder).wait_for()


def open_single(page: Page, folder: Path) -> None:
    """Opens a folder in Single, whichever mode it is taken for: one without an app is taken for Batch."""
    open_folder(page, folder)
    page.wait_for_selector("main [aria-pressed=true]")
    page.click("main button >> text=Single")


def names(page: Page) -> list[str]:
    return page.eval_on_selector_all("[role=option]", "tiles => tiles.map(tile => tile.children[1].textContent)")


def picked(page: Page) -> str:
    return page.inner_text("[role=option][aria-selected=true] >> span >> nth=0")


def wait_for_pictures(page: Page) -> None:
    ready = "[...document.querySelectorAll('main img')].every((picture) => picture.complete && picture.naturalWidth > 0)"
    page.wait_for_function(ready)


SCROLL = """async (pixelsPerSecond) => {
  const list = document.querySelector('[role=listbox]');
  const missing = () => {
    const box = list.getBoundingClientRect();
    const pictures = [...list.querySelectorAll('img')].filter((picture) => {
      const place = picture.getBoundingClientRect();
      return place.bottom > box.top && place.top < box.bottom;
    });
    return pictures.filter((picture) => !picture.complete).length / Math.max(1, pictures.length);
  };
  list.scrollTop = 0;
  const frames = [], unready = [];
  let last = await new Promise(requestAnimationFrame);
  const start = last;
  while (last - start < 4000) {
    const now = await new Promise(requestAnimationFrame);
    frames.push(now - last);
    unready.push(missing());
    list.scrollTop += (now - last) * pixelsPerSecond / 1000;
    last = now;
  }
  const stopped = performance.now();
  while (missing() > 0 && performance.now() - stopped < 5000) await new Promise(requestAnimationFrame);
  const settled = performance.now() - stopped;
  frames.sort((a, b) => a - b);
  const at = (share) => +frames[Math.floor(frames.length * share)].toFixed(1);
  return {
    framesPerSecond: +(frames.length / 4).toFixed(1), median: at(0.5), slowest1Percent: at(0.99),
    longest: at(0.9999), scrolled: Math.round(list.scrollTop),
    unreadyShare: +(unready.reduce((a, b) => a + b, 0) / unready.length).toFixed(3), settledAfter: Math.round(settled),
    elementCount: document.querySelectorAll('*').length,
  };
}"""


class Checks:
    def __init__(self, app: App, page: Page, library: Path, screenshots: Path | None) -> None:
        self.app, self.page, self.library, self.screenshots = app, page, library, screenshots

    def shoot(self, name: str) -> None:
        wait_for_pictures(self.page)
        if self.screenshots:
            self.screenshots.mkdir(parents=True, exist_ok=True)
            self.page.screenshot(path=self.screenshots / f"{name}.png")

    def pasting(self) -> None:
        page, game = self.page, self.library / "GameA"
        previous_text = read_clipboard_text()
        if previous_text is None:
            print("paste: NOT TESTED, the clipboard holds something that can't be put back")
            open_folder(page, game)
            drag(page, "drop", [self.library / "GameC" / "cover.png"])
            page.wait_for_selector("[role=option] >> text=cover.png")
            return
        paste_files(page, [game], previous_text)
        title(page, game).wait_for()
        heading(page, "Icons Found (1)")
        assert picked(page) == "GameA.exe"
        page.wait_for_selector("text=Will be copied into the folder")
        broken = self.library / "broken.ico"
        broken.write_text("not an icon")
        paste_files(page, [self.library / "Vectors" / "logo.svg", broken, self.library / "GameA" / "readme.txt"], previous_text)
        page.wait_for_selector("text=No icon could be read from broken.ico.")
        page.click("main [aria-label=Dismiss]")
        assert picked(page) == "logo.svg"
        path = self.library / "GameC" / "cover.png"
        paste(page, CF_UNICODETEXT, f'"{path}"\0'.encode("utf-16-le"), previous_text)
        page.wait_for_selector("[role=option] >> text=cover.png")
        assert names(page) == ["cover.png", "logo.svg", "GameA.exe"], names(page)
        paste(page, CF_UNICODETEXT, "just words\0".encode("utf-16-le"), previous_text)
        page.wait_for_selector("text=Nothing there is a folder or an icon file")
        print("paste: a folder opens, several files and a copied path join the top, and an unusable one is named")

    def unapplied_picks(self) -> None:
        page, game = self.page, self.library / "GameA"
        drag(page, "drop", [self.library / "GameB"])
        page.wait_for_selector("text=Discard the Icons You Picked?")
        self.shoot("discard-dialog")
        page.keyboard.press("Escape")
        page.wait_for_selector("[role=alertdialog]", state="detached")
        assert title(page, game).is_visible() and picked(page) == "cover.png"
        page.click("main button >> text=Batch")
        page.click("[role=alertdialog] >> text=Cancel")
        drag(page, "drop", [self.library / "No Such Folder"])
        page.wait_for_selector("text=Nothing there is a folder or an icon file")
        print("unapplied picks: opening another folder or changing mode asks first")

    def applying(self) -> None:
        page, game = self.page, self.library / "GameA"
        page.wait_for_selector("text=Will be converted to an icon")
        page.click("text=Apply")
        page.wait_for_selector("text=Icon set")
        page.wait_for_selector("text=Copied into the folder (folder-icon.ico).")
        assert (game / "folder-icon.ico").is_file()
        assert page.locator("section:has(h2:text('Recent Icons')) button").count() == 1
        self.shoot("applied")
        # Applied, so leaving asks nothing.
        open_folder(page, self.library / "GameB")
        page.wait_for_selector("h2 >> text=/^Icons Found \\(/")
        page.click("section:has(h2:text('Recent Icons')) button")
        assert names(page)[:2] == ["cover.png", "GameB.exe"], names(page)
        page.click("[role=option] >> text=GameB.exe")
        page.click("text=Apply")
        page.wait_for_selector("text=Icon set")
        assert page.locator("section:has(h2:text('Recent Icons')) button").count() == 2
        page.click("text=Remove Icon")
        page.wait_for_selector("text=Icon removed")
        page.wait_for_selector("text=Standard folder icon.")
        assert not (self.library / "GameB" / "folder-icon.ico").exists() and page.is_disabled("text=Remove Icon")
        page.click("main [aria-label=Dismiss]")
        page.wait_for_selector("text=Icon removed", state="detached")
        print("applying: set, removed, and kept among the recent icons, which another folder can take")

    def other_pages_keep_the_folder(self) -> None:
        page = self.page
        page.click("[role=option] >> text=cover.png")
        page.click("[aria-label=Settings]")
        page.select_option("select >> nth=1", "link")
        page.click("[aria-label=Back]")
        assert picked(page) == "cover.png"
        page.click("[role=option] >> text=GameB.exe")
        page.wait_for_selector("text=Will be linked to bin\\x64\\GameB.exe.")
        page.click("text=Apply")
        page.wait_for_selector("text=Linked to bin\\x64\\GameB.exe.")
        print("other pages: the folder's page comes back as it was, and follows Icon Target")

    def version_folder(self) -> None:
        page = self.page
        open_folder(page, self.library / "Updater")
        page.wait_for_selector("text=This Link Will Break at the Next Update")
        self.shoot("version-folder")
        page.click("[aria-label=Settings]")
        page.select_option("select >> nth=1", "copy")
        page.click("[aria-label=Back]")
        page.wait_for_selector("text=This Link Will Break at the Next Update", state="detached")
        print("version folder: a link into it warns, a copy doesn't")

    def show_as_browsed(self, file: str) -> None:
        """Shows the page as if the folder's icons were a file's, without Browse."""
        folder = invoke(self.page, "current_folder")
        folder["version"] += 0.5
        folder["single"]["picker"]["module"] = file
        invoke(self.page, "plugin:event|emit", event="folder-changed", payload=folder)

    def browsing(self) -> None:
        page = self.page
        page.click("text=Browse")
        is_windows_own = answer_file_window(self.app, None)
        page.wait_for_selector("button:not([aria-busy=true]) >> text=Browse")
        if not is_windows_own:
            self.show_as_browsed("imageres.dll")
            page.wait_for_selector("h2 >> text=Icons in imageres.dll")
            self.shoot("browsed-file")
            page.click("text=Back to the Folder's Icons")
            page.wait_for_selector("h2 >> text=/^Icons Found \\(/")
            print("browse: cancelled. Choosing a file NOT TESTED: a file manager replaces Windows' window for it")
            return
        page.click("text=Browse")
        answer_file_window(self.app, Path(r"C:\Windows\System32\imageres.dll"))
        page.wait_for_selector("h2 >> text=Icons in imageres.dll")
        self.shoot("browsed-file")
        page.click("[role=option] >> nth=5")
        page.wait_for_selector("[role=option][aria-selected=true] >> text=icon 6")
        page.click("text=Back to the Folder's Icons")
        page.wait_for_selector("h2 >> text=/^Icons Found \\(/")
        assert picked(page) == "imageres.dll" and names(page)[:2] == ["imageres.dll", "updater.exe"], names(page)
        page.click("text=Browse")
        answer_file_window(self.app, self.library / "Vectors" / "logo.svg")
        page.wait_for_selector("[role=option][aria-selected=true] >> text=logo.svg")
        print("browse: cancelled, a file with several icons, and one with a single icon")

    def dropping(self) -> None:
        page = self.page
        files = [self.library / "GameC" / "cover.png", self.library / "Shortcuts" / "Play.url"]
        drag(page, "enter", files)
        page.wait_for_selector("text=Use as Icon")
        self.shoot("drag-over-single")
        drag(page, "over", [], y=20)
        page.wait_for_selector("text=Drop this file under the title bar")
        drag(page, "drop", files, y=20)
        page.wait_for_selector("text=Use as Icon", state="detached")
        assert "cover.png" not in names(page)
        drag(page, "drop", files)
        page.wait_for_selector("[role=option][aria-selected=true] >> text=cover.png")
        assert names(page)[:2] == ["cover.png", "Play.url"], names(page)
        page.click("text=Apply")
        page.wait_for_selector("text=Icon set")
        print("drops: several files join the page under the pointer, and the title bar takes none")

    def shortcuts(self) -> None:
        page = self.page
        open_single(page, self.library / "Shortcuts")
        heading(page, "Icons Found (2)")
        page.click("text=Include Shortcuts")
        page.wait_for_selector("text=No Icons Found")
        page.wait_for_selector("text=Pick an icon on the right.")
        self.shoot("nothing-found")
        page.click("text=Include Shortcuts")
        heading(page, "Icons Found (2)")
        shortcut = self.library / "Linked Game.lnk"
        drag(page, "drop", [shortcut])
        page.get_by_text(f"Opened through the shortcut {shortcut}").wait_for()
        page.wait_for_selector("[role=option]")
        page.click("text=Apply")
        page.wait_for_selector("text=Icon set")
        page.wait_for_selector("text=Copied into the folder (folder-icon.ico).")
        self.shoot("through-shortcut")
        print("shortcuts: hidden and shown again, and one to a folder opens it")

    def folders_without_icons(self) -> None:
        page = self.page
        open_single(page, self.library / "GameD")
        page.wait_for_selector("text=custom.ico.")
        (self.library.parent / "test-icons" / "custom.ico").unlink()
        open_single(page, self.library / "GameD")
        page.wait_for_selector("text=Explorer can't show this folder's icon")
        self.shoot("broken-icon")
        open_single(page, self.library / "Empty")
        page.wait_for_selector("text=No Icons Found")
        assert page.is_disabled("text=Apply")
        print("broken link: said, and a folder without icons says so")

    def batch(self) -> None:
        page = self.page
        open_folder(page, self.library)
        page.wait_for_selector("h2 >> text=Not Available Yet")
        drag(page, "enter", [self.library / "GameC" / "cover.png"])
        page.wait_for_selector("text=Switch to Single to use this file as an icon")
        drag(page, "leave", [])
        self.shoot("batch")
        page.click("text=Use Single")
        page.wait_for_selector("[role=option]")
        open_folder(page, Path("C:\\"))
        page.wait_for_selector("text=a drive can't take an icon itself")
        assert page.is_disabled("main button >> text=Single")
        print("batch: says it isn't built yet, and offers Single except for a drive")

    def refusal(self, elevate: bool) -> None:
        page, locked = self.page, self.library / "Locked"
        open_folder(page, locked)
        page.wait_for_selector("[role=option]")
        page.click("text=Apply")
        page.wait_for_selector("text=Windows refused 1 folder")
        self.shoot("refused")
        assert not (locked / "folder-icon.ico").exists()
        print("protected folder: refused, and the retry is offered")
        if not elevate:
            return
        for start, done in (("Apply", "Icon set"), ("Remove Icon", "Icon removed")):
            page.click(f"text={start}")
            page.wait_for_selector("text=Windows refused 1 folder")
            page.click("text=Retry as Admin")
            page.wait_for_selector(f"text={done}", timeout=60_000)
            assert (locked / "folder-icon.ico").is_file() == (start == "Apply")
        assert invoke(page, "is_window_elevated") is False
        print("protected folder: icon set and removed through the elevated copy, the window still not elevated")

    def divider(self) -> None:
        page = self.page
        divider = page.locator("[role=separator]")
        box = divider.bounding_box()
        page.mouse.move(box["x"] + 8, box["y"] + 50)
        page.mouse.down()
        page.mouse.move(box["x"] + 100, box["y"] + 50, steps=5)
        page.mouse.up()
        assert divider.get_attribute("aria-valuenow") == "460", divider.get_attribute("aria-valuenow")
        divider.press("ArrowLeft")
        assert divider.get_attribute("aria-valuenow") == "400"
        divider.dblclick()
        assert divider.get_attribute("aria-valuenow") == "340"
        divider.press("ArrowRight")
        saved = self.app.data / "settings.json"
        wait_until(lambda: json.loads(saved.read_text("utf-8-sig"))["SingleModeColumnWidth"] == 400, "the width to be saved")
        print("divider: dragged by whole icons, moved with the arrows, reset by a double-click")

    def after_a_restart(self) -> None:
        page = self.page
        open_single(page, self.library / "GameC")
        page.wait_for_selector("[role=option]")
        assert page.locator("[role=separator]").get_attribute("aria-valuenow") == "400"
        recent = page.locator("section:has(h2:text('Recent Icons')) button")
        count = recent.count()
        assert count >= 3, count
        first = recent.first.get_attribute("aria-label")
        self.shoot("restarted")
        recent.first.click(button="right")
        page.wait_for_selector("[role=menuitem]")
        self.shoot("recent-menu")
        page.keyboard.press("Escape")
        page.wait_for_selector("[role=menu]", state="detached")
        recent.first.click(button="right")
        page.click("text=Remove from Recent Icons")
        wait_until(lambda: recent.count() == count - 1, "the recent icon to go")
        assert recent.first.get_attribute("aria-label") != first
        print(f"restart: {count} recent icons and the divider are back; a right-click takes one off")

    def many_icons(self, folder: Path) -> None:
        page = self.page
        start = time.monotonic()
        open_folder(page, folder)
        page.wait_for_selector("[role=option] img", timeout=60_000)
        found = page.inner_text("section[aria-label^='Icons Found'] h2")
        print(f"grid: {found} in {time.monotonic() - start:.1f} s")
        page.click("text=/^Show All/")
        page.wait_for_selector("text=/^Show All/", state="detached")
        page.focus("[role=option][tabindex='0']")
        page.keyboard.press("End")
        last = page.evaluate("[document.activeElement.ariaPosInSet, document.activeElement.ariaSetSize]")
        assert last[0] == last[1], last
        page.keyboard.press("Home")
        assert page.evaluate("document.activeElement.ariaPosInSet") == "1"
        self.shoot("many-icons")
        for speed in (1500, 6000):
            print(f"grid at {speed} px/s:", json.dumps(page.evaluate(SCROLL, speed)))


def check_drop(page: Page, library: Path) -> None:
    script = Path(__file__).with_name("drop.ps1")
    open_folder(page, library / "GameA")
    page.wait_for_selector("[role=option]")
    page.evaluate("""() => {
      window.sawOverlay = false;
      new MutationObserver(() => { window.sawOverlay ||= document.body.innerText.includes('Use as Icon') })
        .observe(document.body, { childList: true, subtree: true });
    }""")
    dropped = str(library / "Vectors" / "logo.svg")
    command = ["powershell", "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", str(script), "Icon Picker (Development)", dropped]
    result = subprocess.run(command, capture_output=True, text=True, timeout=DROP_TIME_LIMIT)
    print("drop:", result.stdout.strip() or result.stderr.strip())
    if result.stdout.startswith("dropped"):
        page.wait_for_selector("[role=option][aria-selected=true] >> text=logo.svg")
        assert page.evaluate("window.sawOverlay")
        print("drop: the window showed where to drop, and the file was added")


def main() -> None:
    drop = "--drop" in sys.argv
    program, many_icons, elevate = Path(sys.argv[1]).resolve(), Path(sys.argv[2]), "--elevate" in sys.argv
    screenshots = Path(sys.argv[sys.argv.index("--screenshots") + 1]) if "--screenshots" in sys.argv else None
    app = App(program)
    library = app.work / "Library" / "Games"
    library.parent.mkdir()
    script = Path(__file__).parents[2] / "tests" / "Make-TestLibrary.ps1"
    command = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(script), "-Path", str(library)]
    subprocess.run(command, check=True, capture_output=True, timeout=60)
    (library / "GameA" / "readme.txt").write_text("not an icon")

    limit = threading.Timer(TIME_LIMIT + (DROP_TIME_LIMIT if drop else 0), app.stop)
    limit.start()
    try:
        with sync_playwright() as playwright:
            app.start()
            page = app.connect(playwright)
            try:
                page.wait_for_selector("text=Drop a Folder Here", timeout=15_000)
                assert invoke(page, "is_window_elevated") is False
                print("window: not elevated")
                checks = Checks(app, page, library, screenshots)
                checks.pasting()
                checks.unapplied_picks()
                checks.applying()
                checks.other_pages_keep_the_folder()
                checks.version_folder()
                checks.browsing()
                checks.dropping()
                checks.shortcuts()
                checks.folders_without_icons()
                checks.batch()
                checks.refusal(elevate)
                checks.divider()
                page.click("[aria-label=Close]", no_wait_after=True)
                app.wait_for_exit()

                app.start()
                checks.page = page = app.connect(playwright)
                page.wait_for_selector("text=Drop a Folder Here", timeout=15_000)
                checks.after_a_restart()
                checks.many_icons(many_icons)
                if drop:
                    check_drop(page, library)
                assert not (app.data / "error.log").exists(), (app.data / "error.log").read_text()
            except Exception:
                if screenshots:
                    page.screenshot(path=screenshots / "failure.png")
                raise
    finally:
        limit.cancel()
        subprocess.run(["icacls", str(library / "Locked"), "/reset", "/T"], capture_output=True, check=False)
        app.clean_up()


main()
