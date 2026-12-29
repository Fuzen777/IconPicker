"""Drives the real window's My Icons page and the icon builder, from the first icon to a folder that uses it.

    python smoke/my_icons.py <the built .exe> [--screenshots <folder>]

Takes about a minute, with icons, folders and a data folder of its own. The mouse is only the page's. The clipboard is used
for a moment: text on it is put back, and with anything else there copying and pasting aren't tried.
"""

import base64
import ctypes
import json
import struct
import sys
import threading
import time
import zlib
from ctypes import wintypes
from pathlib import Path

from playwright.sync_api import Page, sync_playwright

from app import App, drag, invoke, make_narrow, wait_for_script, wait_until
from clipboard import CF_HDROP, CF_UNICODETEXT, paste_files, read_clipboard_text, write_clipboard

TIME_LIMIT = 200
user32 = ctypes.WinDLL("user32")



class FileInfo(ctypes.Structure):
    _fields_ = [
        ("icon", ctypes.c_void_p),
        ("icon_index", ctypes.c_int),
        ("attributes", wintypes.DWORD),
        ("name", ctypes.c_wchar * 260),
        ("type", ctypes.c_wchar * 80),
    ]


ICON_LOCATION = 0x1000
get_file_info = ctypes.WinDLL("shell32").SHGetFileInfoW
get_file_info.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, ctypes.POINTER(FileInfo), wintypes.UINT, wintypes.UINT]
get_file_info.restype = ctypes.c_size_t


def icon_of(folder: Path) -> Path:
    """The icon file Windows gives a folder, as in Explorer."""
    info = FileInfo()
    get_file_info(str(folder), 0, ctypes.byref(info), ctypes.sizeof(info), ICON_LOCATION)
    return Path(info.name)


ONE_COLOR = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path fill="#333" d="M10 1l9 18H1z"/></svg>'
TWO_COLORS = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path fill="#c33" d="M1 1h18v18H1z"/>'
    '<circle cx="10" cy="10" r="5" fill="#fc3"/></svg>'
)

# Notes when a preview is painted, and how long after the last move of the pointer.
WATCH_DRAWINGS = """() => {
  window.drawings = [];
  const paint = CanvasRenderingContext2D.prototype.putImageData;
  CanvasRenderingContext2D.prototype.putImageData = function (picture, ...place) {
    if (picture.width === 256) window.drawings.push(performance.now());
    return paint.call(this, picture, ...place);
  };
}"""


def write_photo(path: Path, width: int, height: int) -> None:
    """A PNG with something different everywhere, as a photo has."""
    rows = bytearray()
    for y in range(height):
        rows.append(0)
        shade = y * 255 // height
        rows += bytes(value for x in range(0, width, 8) for value in (x * 255 // width, shade, (x ^ y) & 255) * 8)

    def chunk(name: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(bytes(rows), 1)) + chunk(b"IEND", b"")
    )


class Checks:
    def __init__(self, app: App, page: Page, files: Path, screenshots: Path | None) -> None:
        self.app, self.page, self.files, self.screenshots = app, page, files, screenshots
        self.saved = app.data / "My icons"

    def shoot(self, name: str) -> None:
        pictures = "[...document.querySelectorAll('img')].every((picture) => picture.complete && picture.naturalWidth > 0)"
        wait_for_script(self.page, pictures, "the pictures")
        if self.screenshots:
            self.screenshots.mkdir(parents=True, exist_ok=True)
            self.page.screenshot(path=self.screenshots / f"{name}.png")

    def wait_for_preview(self, place: str = "myIcons") -> dict:
        """Waits until every change is drawn. Gives the builder."""

        def is_drawn() -> bool:
            look = invoke(self.page, "builder", place=place)["look"]
            return self.page.get_attribute("[data-drawn-look]", "data-drawn-look") == str(look)

        wait_until(is_drawn, "the preview")
        return invoke(self.page, "builder", place=place)

    def builder(self, place: str = "myIcons") -> dict:
        return invoke(self.page, "builder", place=place)

    def names(self) -> list[str]:
        return self.page.eval_on_selector_all("[data-saved-icons] [role=option]", "tiles => tiles.map(tile => tile.innerText.trim())")

    def icon_folders(self) -> dict[str, Path]:
        """Each saved icon's folder on the disk, by the icon's name."""
        recipes = self.saved.glob("*/recipe.json")
        return {json.loads(recipe.read_text("utf-8-sig"))["Name"]: recipe.parent for recipe in recipes}

    def drop(self, name: str, x: float) -> None:
        drag(self.page, "drop", [self.files / name], x=x)

    def set_slider(self, label: str, value: float) -> None:
        self.page.get_by_role("slider", name=label).fill(str(value))

    def default_look(self) -> None:
        """Chosen in Settings, then from the builder, and put back."""
        page = self.page
        settings = self.app.data / "settings.json"
        saved = lambda: json.loads(settings.read_text("utf-8-sig"))["DefaultIconStyle"]
        page.click("[aria-label=Settings]")
        page.click("[aria-label='Show Options']")
        reset = page.get_by_role("button", name="Reset to Default")
        reset.wait_for()
        assert reset.is_disabled(), "nothing was chosen yet"
        page.click("main >> [aria-label=Circle]")
        wait_until(lambda: settings.exists() and (saved() or {}).get("Shape") == "Circle", "the default look to be saved")
        page.get_by_role("checkbox", name="Automatic Icon Color").click()
        page.wait_for_selector("button >> text=/^Icon Color$/")
        wait_until(lambda: saved()["IconColor"] == "#FFFFFF", "the default icon color")
        page.get_by_role("checkbox", name="Automatic Icon Color").click()
        wait_until(lambda: saved()["IconColor"] is None, "the automatic icon color")
        self.set_slider("Outline", 2)
        page.wait_for_selector("text=Outline Color")
        self.shoot("defaults-light")
        page.emulate_media(color_scheme="dark")
        self.shoot("defaults-dark")
        page.emulate_media(color_scheme="light")

        page.click("nav >> text=My Icons")
        wait_until(lambda: self.builder()["shape"] == "Circle", "the default look in an empty builder")
        self.drop("mark.svg", 900)
        wait_until(lambda: self.builder()["source"] == "mark", "the file")
        view = self.wait_for_preview()
        assert (view["shape"], view["outline"], view["isDefaultStyle"]) == ("Circle", 2, True), view
        choose = page.get_by_role("button", name="Set as Default")
        assert choose.is_disabled()
        page.click("[aria-label=Square]")
        wait_until(choose.is_enabled, "Set as Default")
        self.shoot("set-as-default")
        choose.click()
        wait_until(choose.is_disabled, "the look to be the default")
        assert saved()["Shape"] == "Square"

        page.click("[aria-label=Settings]")
        page.click("[role=alertdialog] >> text='Discard'")
        page.click("[aria-label='Show Options']")
        page.wait_for_selector("main >> [aria-label=Square][aria-pressed=true]")
        reset.click()
        wait_until(lambda: saved() is None, "the app's own looks")
        page.wait_for_selector("main >> [aria-label='Rounded Square'][aria-pressed=true]")
        wait_until(reset.is_disabled, "nothing left to reset")
        page.click("[aria-label='Hide Options']")
        page.click("nav >> text=My Icons")
        wait_until(lambda: self.builder()["shape"] == "None", "the empty builder's own look")
        print("default look: set in Settings and from the builder, taken by new icons, and put back")

    def first_icon(self) -> None:
        page = self.page
        page.click("nav >> text=My Icons")
        page.wait_for_selector("text=No Icons Yet")
        page.wait_for_selector("text=Choose an icon to start.")
        assert page.is_disabled("text=Save to My Icons") and page.is_disabled("[aria-label=Edit]")
        self.shoot("empty-light")
        page.click("text=Browse Built-In Icons")
        page.wait_for_selector("[role=listbox] >> [role=option] >> nth=20")
        self.shoot("built-in-icons")
        page.fill("[aria-label='Search Icons']", "zzzz")
        page.wait_for_selector("text=No built-in icon matches.")
        page.fill("[aria-label='Search Icons']", "star")
        page.click("button >> text=Filled")
        page.click("[role=option][aria-label=Star]")
        view = self.wait_for_preview()
        assert "Star" in view["source"] and view["isDirty"], view
        print("built-in icons: found by name, regular or filled")

    def looks(self) -> None:
        page = self.page
        page.click("[aria-label='Rounded Square']")
        page.click("button >> text=Background Color")
        self.shoot("color-panel")
        page.click("[role=dialog] >> [aria-label='#107C10']")
        page.fill("[role=dialog] >> [aria-label='Hex Value']", "#8764b8")
        page.keyboard.press("Escape")
        page.wait_for_selector("[role=dialog]", state="detached")
        self.set_slider("Outline", 4)
        page.wait_for_selector("text=Outline Color")
        view = self.wait_for_preview()
        assert (view["shape"], view["backgroundColor"], view["outline"]) == ("Rounded", "#8764B8", 4), view

        slider = page.get_by_role("slider", name="Icon Size")
        size = view["iconSize"]
        slider.hover()
        page.mouse.wheel(0, 120)
        wait_until(lambda: self.builder()["iconSize"] == size - 5, "the wheel to nudge the size")
        slider.click(button="right")
        wait_until(lambda: self.builder()["iconSize"] == size, "a right-click to put the size back")
        page.locator("canvas[width='256']").hover()
        page.mouse.wheel(0, -120)
        wait_until(lambda: self.builder()["iconSize"] == size + 5, "the wheel over the preview")
        page.get_by_label("Name", exact=True).fill("Star One")
        self.wait_for_preview()
        self.shoot("built-light")
        page.click("text=Save to My Icons")
        wait_until(lambda: self.names() == ["Star One"], "the saved icon")
        assert not self.builder()["isDirty"]
        folder = self.icon_folders()["Star One"]
        assert (folder / "desktop.ini").exists() and list(folder.glob("*.ico")), list(folder.iterdir())
        self.shoot("saved-light")
        print("looks: shape, colors, outline, wheel and right-click; the saved folder shows its own icon")

    def folder_look(self) -> None:
        """An icon moved on a colored folder, saved and opened again, and one that hardly shows. The default look from the builder."""
        page = self.page
        page.click("[aria-label='Windows Folder']")
        view = self.wait_for_preview()
        assert not view["isFolderColored"] and view["iconColor"] != "#FFFFFF" and not view["hardlyShows"], view
        self.shoot("folder-yellow")
        page.click("button >> text=Folder Color")
        page.fill("[role=dialog] >> [aria-label='Hex Value']", "#3b8ee0")
        page.keyboard.press("Escape")
        self.set_slider("Icon Size", 30)
        assert self.wait_for_preview()["folderColor"] == "#3B8EE0"
        box = page.locator("canvas[width='256']").bounding_box()
        x, y = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
        page.evaluate(WATCH_DRAWINGS)
        page.mouse.move(x, y)
        page.mouse.down()
        for step in range(1, 41):
            page.mouse.move(x + step, y + step / 2)
            page.wait_for_timeout(8)
        assert len(page.evaluate("window.drawings")) > 5, "the preview didn't follow the pointer"
        page.mouse.up()
        self.wait_for_preview()
        self.shoot("folder-moved-light")
        page.emulate_media(color_scheme="dark")
        self.shoot("folder-moved-dark")
        page.emulate_media(color_scheme="light")
        page.click("text=Save to My Icons")
        recipe = self.icon_folders()["Star One"] / "recipe.json"
        style = lambda: json.loads(recipe.read_text("utf-8-sig"))["Style"]
        wait_until(lambda: style()["FolderColor"] == "#3B8EE0", "the folder to be saved")
        assert style()["FolderOffsetX"] > 0.1 and style()["FolderOffsetY"] > 0.05, style()
        page.locator("canvas[width='256']").dblclick()
        page.click("button >> text=Back to Yellow")
        assert not self.wait_for_preview()["isFolderColored"]

        page.click("[aria-label='Rounded Square']")
        page.click("button >> text=Icon Color")
        page.click("[role=dialog] >> [aria-label='#FFFFFF']")
        page.keyboard.press("Escape")
        page.click("button >> text=Background Color")
        page.fill("[role=dialog] >> [aria-label='Hex Value']", "#f5e9c8")
        page.keyboard.press("Escape")
        page.wait_for_selector("text=The icon hardly shows on this background.")
        self.wait_for_preview()
        self.shoot("hardly-shows")
        page.click("text=Fix Icon")
        page.wait_for_selector("text=The icon hardly shows on this background.", state="detached")
        view = self.wait_for_preview()
        assert view["backgroundColor"] == "#F5E9C8" and view["iconColor"] != "#FFFFFF", view
        self.shoot("fixed-icon")
        page.click("button >> text=Icon Color")
        page.click("[role=dialog] >> [aria-label='#FFFFFF']")
        page.keyboard.press("Escape")
        page.click("text=Fix Background")
        page.wait_for_selector("text=The icon hardly shows on this background.", state="detached")
        assert self.wait_for_preview()["backgroundColor"] not in ("#F5E9C8", "#8764B8")
        page.click("button >> text=Background Color")
        page.fill("[role=dialog] >> [aria-label='Hex Value']", "#8764b8")
        page.keyboard.press("Escape")

        look = self.wait_for_preview()["look"]
        page.click("text=Edit Default Look")
        page.wait_for_selector("h2 >> text=Default Look")
        self.shoot("default-look")
        page.click("[data-builder] >> [aria-label=Circle]")
        # The button says what is saved. The file itself can't be read while the app replaces it.
        reset = page.get_by_role("button", name="Reset to Default")
        wait_until(reset.is_enabled, "the default look")
        reset.click()
        wait_until(reset.is_disabled, "the app's own looks")
        page.click("[data-builder] >> text=Back")
        page.wait_for_selector("button >> text=Set as Default")
        assert self.builder()["look"] == look, "the icon being built changed"
        page.click("text=Save to My Icons")
        wait_until(lambda: not self.builder()["isDirty"], "the icon to be saved")
        print("folder: colored, its icon moved, saved and centered; a pale background warned about and fixed; the default look edited")

    def visible_edges(self) -> None:
        """The preview's box and the tiles of icons whose edge would vanish, in both themes."""
        page = self.page

        def set_color(button: str, color: str) -> None:
            page.click(f"button >> text={button}")
            page.fill("[role=dialog] >> [aria-label='Hex Value']", color)
            page.keyboard.press("Escape")

        def box() -> str:
            return page.eval_on_selector("[data-builder] .icon-box", "box => getComputedStyle(box).backgroundColor")

        def beside_icon(name: str) -> list[int]:
            """The color a tile shows just left of its icon, which has a margin there."""
            picture = page.locator(f"[data-saved-icons] [role=option]:has-text('{name}') img")
            shown = base64.b64encode(picture.screenshot()).decode()
            return page.evaluate("""async (png) => {
              const image = new Image()
              image.src = `data:image/png;base64,${png}`
              await image.decode()
              const canvas = new OffscreenCanvas(image.width, image.height)
              const context = canvas.getContext("2d")
              context.drawImage(image, 0, 0)
              return [...context.getImageData(image.width * 0.05, image.height / 2, 1, 1).data].slice(0, 3)
            }""", shown)

        dark, light = "rgb(32, 32, 32)", "rgb(243, 243, 243)"
        page.click("[aria-label='Rounded Square']")
        set_color("Background Color", "#000000")
        self.set_slider("Outline", 4)
        set_color("Outline Color", "#ffffff")
        self.wait_for_preview()
        wait_until(lambda: box() == dark, "a dark box for a white outline")
        self.shoot("outline-light")
        page.emulate_media(color_scheme="dark")
        assert box() not in (dark, light), "the outline shows on the theme's own"
        self.shoot("outline-dark")
        self.set_slider("Outline", 0)
        self.wait_for_preview()
        wait_until(lambda: box() == light, "a light box for a black shape")
        page.get_by_label("Name", exact=True).fill("Black Square")
        page.click("text=Save to My Icons")
        wait_until(lambda: "Black Square" in self.names(), "the black icon")
        wait_until(lambda: beside_icon("Black Square") == [243, 243, 243], "a light plate behind the black icon")
        self.shoot("black-dark")
        page.emulate_media(color_scheme="light")
        assert box() not in (dark, light), "a black shape shows on the theme's own"
        wait_until(lambda: beside_icon("Black Square") != [243, 243, 243], "no plate where it shows")
        self.shoot("black-light")

        # As it was, for the steps after.
        page.get_by_label("Name", exact=True).fill("Star One")
        set_color("Background Color", "#8764b8")
        self.set_slider("Outline", 4)
        self.wait_for_preview()
        page.click("text=Save to My Icons")
        wait_until(lambda: self.names() == ["Star One"] and not self.builder()["isDirty"], "the icon as it was")
        print("edges: the box and the tiles turn dark or light where an icon would vanish, in both themes")

    def leaving(self) -> None:
        page = self.page
        page.click("[aria-label=Circle]")
        for leave in ("nav >> text=Home", "[aria-label=Settings]", "[aria-label=Back]", "text=New Icon"):
            page.click(leave)
            page.wait_for_selector("text=Discard Your Changes to This Icon?")
            page.click("[role=alertdialog] >> text=Cancel")
        drag(page, "drop", [self.files / "Some Game"])
        page.wait_for_selector("text=Discard Your Changes to This Icon?")
        self.shoot("discard")
        page.click("[role=alertdialog] >> text=Cancel")
        assert self.builder()["shape"] == "Circle"
        page.click("text=New Icon")
        page.click("[role=alertdialog] >> text='Discard'")
        page.wait_for_selector("text=Choose an icon to start.")
        page.click("nav >> text=Home")
        page.click("nav >> text=My Icons")
        page.wait_for_selector("[data-saved-icons] [role=option]")
        print("leaving: every way out asks once something isn't saved, and only then")

    def saved_icons(self) -> None:
        page = self.page
        page.dblclick("[role=option] >> text=Star One")
        self.wait_for_preview()
        assert self.builder()["name"] == "Star One" and not self.builder()["isDirty"]
        page.click("[aria-label=Duplicate]")
        wait_until(lambda: "Star One (copy)" in self.names(), "the copy")
        page.click("[aria-label=Rename]")
        page.wait_for_selector("[role=dialog] >> text=New Name")
        self.shoot("rename")
        page.keyboard.type("Second")
        page.keyboard.press("Enter")
        wait_until(lambda: sorted(self.names()) == ["Second", "Star One"], "the new name")
        page.click("[role=option] >> text=Second", button="right")
        page.wait_for_selector("[role=menuitem]")
        self.shoot("menu")
        page.click("[role=menuitem] >> text=Edit")
        wait_until(lambda: self.builder()["name"] == "Second", "the copy in the builder")
        page.click("[aria-label='Windows Folder']")
        page.click("text=Save to My Icons")
        wait_until(lambda: not self.builder()["isDirty"], "the edit to be saved")
        folders = self.icon_folders()
        assert sorted(folders) == ["Second", "Star One"], folders
        # What Explorer itself takes for each folder's icon.
        for folder in folders.values():
            assert icon_of(folder).is_file() and icon_of(folder).parent == folder, icon_of(folder)
        page.click("[aria-label=Delete]")
        page.wait_for_selector("text=Delete Second?")
        page.click("[role=alertdialog] >> text=Delete >> nth=-1")
        wait_until(lambda: self.names() == ["Star One"], "the icon to go")
        page.wait_for_selector("text=Choose an icon to start.")
        assert not folders["Second"].exists()
        print("saved icons: edited, duplicated, renamed and deleted, each folder with its own icon in Explorer")

    def files_in_the_builder(self) -> None:
        page = self.page
        drag(page, "enter", [self.files / "mark.svg"], x=100)
        page.wait_for_selector("text=Start a New Icon")
        self.shoot("drag-over-list")
        drag(page, "over", [], x=800)
        page.wait_for_selector("text=Use as Icon")
        self.shoot("drag-over-builder")
        self.drop("mark.svg", 800)
        self.wait_for_preview()
        page.click("label >> text=Custom Color")
        page.wait_for_selector("button >> text=Icon Color")
        self.drop("badge.svg", 100)
        page.click("[role=alertdialog] >> text='Discard'")
        page.wait_for_selector("text=This SVG has several colors, which are kept.")
        self.drop("broken.svg", 800)
        page.wait_for_selector("text=broken.svg can't be read.")
        assert self.builder()["source"] == "badge"
        self.shoot("unreadable")
        drag(page, "drop", [Path(r"C:\Windows\System32\imageres.dll")], x=800)
        page.wait_for_selector("h2 >> text=imageres.dll")
        page.wait_for_selector("[data-builder] [role=option] >> nth=5")
        self.shoot("module")
        page.click("[data-builder] [role=option] >> nth=5")
        page.wait_for_selector("text=From imageres")
        self.wait_for_preview()
        print("files: an SVG in one color or several, a broken one, and an icon out of a .dll")

    def clipboard(self) -> None:
        page = self.page
        previous_text = read_clipboard_text()
        if previous_text is None:
            print("clipboard: NOT TESTED, it holds something that can't be put back")
            return
        paste_files(page, [self.files / "mark.svg"], previous_text)
        page.wait_for_selector("text=From mark")
        saved = page.locator("[role=option] >> text=Star One")
        folder = self.icon_folders()["Star One"]
        try:
            for label, expected in (("Copy Icon Path", str(next(folder.glob("*.ico")))), ("Copy Folder Path", str(folder))):
                saved.click(button="right")
                page.click(f"[role=menuitem] >> text={label}")
                wait_until(lambda: read_clipboard_text() == expected, label)  # noqa: B023
            saved.click(button="right")
            page.click("[role=menuitem] >> text='Copy Icon'")
            png = user32.RegisterClipboardFormatW("PNG")
            wait_until(lambda: user32.IsClipboardFormatAvailable(png) and user32.IsClipboardFormatAvailable(CF_HDROP), "the picture")
        finally:
            write_clipboard(CF_UNICODETEXT, f"{previous_text}\0".encode("utf-16-le") if previous_text else b"")
        print("clipboard: a pasted file is the glyph; an icon's paths, picture and file are copied")

    def photo(self) -> None:
        page = self.page
        start = time.monotonic()
        self.drop("photo.png", 800)
        page.wait_for_selector("text=From photo")
        page.click("[aria-label=Square]")
        page.click("label >> text=Fill Shape")
        self.wait_for_preview()
        print(f"photo of 12 megapixels: opened, on a square and filling it in {time.monotonic() - start:.1f} s")
        page.evaluate(WATCH_DRAWINGS)
        self.set_slider("Zoom", 150)
        self.wait_for_preview()
        box = page.locator("canvas[width='256']").bounding_box()
        x, y = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2

        def measure(what: str, move) -> None:
            page.evaluate("window.drawings = []")
            start = page.evaluate("performance.now()")
            move()
            moved = page.evaluate("performance.now()")
            during = [time for time in page.evaluate("window.drawings") if time <= moved]
            gaps = sorted(after - before for before, after in zip([start, *during], during))
            assert gaps, f"nothing was drawn while {what}"
            self.wait_for_preview()
            rate = len(during) / (moved - start) * 1000
            settled = page.evaluate("window.drawings.at(-1)") - moved
            print(f"photo, {what}: {rate:.0f} drawings per second, {gaps[len(gaps) // 2]:.0f} ms apart (longest {gaps[-1]:.0f}), "
                  f"everything drawn {settled:.0f} ms after the end")

        def drag_it() -> None:
            page.mouse.down()
            for step in range(120):
                page.mouse.move(x + step % 60, y + step % 40)
                page.wait_for_timeout(8)
            page.mouse.up()

        def zoom_it() -> None:
            for step in range(24):
                page.mouse.wheel(0, -120 if step < 12 else 120)
                page.wait_for_timeout(40)

        page.mouse.move(x, y)
        measure("dragging", drag_it)
        measure("zooming", zoom_it)
        self.shoot("photo")
        page.locator("canvas[width='256']").dblclick()
        self.wait_for_preview()

    def dialog(self) -> None:
        page, game = self.page, self.files / "Some Game"
        drag(page, "drop", [game])
        page.click("[role=alertdialog] >> text='Discard'")
        # Without an app in it, it is taken for Batch.
        page.wait_for_selector("main [aria-pressed=true]")
        page.click("main button >> text=Single")
        page.wait_for_selector("[role=option] >> text=logo.svg")
        page.click("main >> button >> text=Icons >> nth=-1")
        page.wait_for_selector("[role=dialog] >> text=Star One")
        page.wait_for_selector("[role=dialog] >> [role=option][aria-label] >> nth=5")
        self.shoot("dialog-list")
        page.click("[role=dialog] >> text=Star One")
        page.wait_for_selector("[role=dialog]", state="detached")
        assert page.inner_text("[role=option][aria-selected=true]").startswith("Star One")
        # Its white outline would vanish in the light theme.
        page.wait_for_selector("main .icon-box[data-in-light=opposite][data-in-dark=own]")
        self.shoot("single-light")
        page.click("text=Customize")
        page.wait_for_selector("[role=dialog] >> text=Build an Icon")
        self.wait_for_preview("folder")
        page.wait_for_selector("text=Save the Changes to My Icons")
        page.click("[role=dialog] >> [aria-label=Circle]")
        self.wait_for_preview("folder")
        self.shoot("dialog-builder")
        page.click("text=Use for This Folder")
        page.wait_for_selector("[role=dialog]", state="detached")
        assert self.icon_folders().keys() == {"Star One"}
        assert json.loads((self.icon_folders()["Star One"] / "recipe.json").read_text("utf-8-sig"))["Style"]["Shape"] == "Rounded"
        page.wait_for_selector("text=Will be copied into the folder")
        page.click("text=Apply")
        page.wait_for_selector("text=Icon set")
        assert (game / "folder-icon.ico").is_file()
        self.shoot("applied")
        page.click("main >> button >> text=Icons >> nth=-1")
        drag(page, "enter", [self.files / "mark.svg"])
        page.wait_for_selector("[role=dialog] >> text=Use as Icon")
        drag(page, "drop", [self.files / "mark.svg"])
        page.wait_for_selector("text=Build an Icon")
        self.wait_for_preview("folder")
        page.click("text=Save to My Icons")
        page.click("text=Use for This Folder")
        page.wait_for_selector("[role=dialog]", state="detached")
        assert self.icon_folders().keys() == {"Star One", "mark"}, self.icon_folders()
        page.click("text=Customize")
        page.wait_for_selector("text=Build an Icon")
        page.keyboard.press("Escape")
        page.wait_for_selector("[role=dialog]", state="detached")
        print("from a folder: a saved icon, a customized one, and a dropped file saved to My Icons; the folder got its icon")

    def themes_and_widths(self) -> None:
        page = self.page
        page.click("nav >> text=My Icons")
        page.dblclick("[role=option] >> text=Star One")
        self.wait_for_preview()
        page.emulate_media(color_scheme="dark")
        self.shoot("wide-dark")
        page.click("[data-builder] >> text=Built-In Icons")
        page.wait_for_selector("[data-builder] [role=option] >> nth=20")
        self.shoot("built-in-icons-dark")
        page.click("[data-builder] >> text=Back")
        make_narrow(page)
        self.wait_for_preview()
        self.shoot("narrow-dark")
        page.emulate_media(color_scheme="light")
        self.shoot("narrow-light")
        page.click("nav >> [aria-label='Some Game']")
        page.click("text=Customize")
        self.wait_for_preview("folder")
        self.shoot("dialog-narrow-light")
        page.keyboard.press("Escape")
        for selector in ("nav", "main"):
            assert page.eval_on_selector(selector, "element => element.scrollWidth <= element.clientWidth + 1"), selector
        print("looks: light, dark and narrow")


def main() -> None:
    program = Path(sys.argv[1]).resolve()
    screenshots = Path(sys.argv[sys.argv.index("--screenshots") + 1]) if "--screenshots" in sys.argv else None
    app = App(program)
    files = app.work / "Files"
    (files / "Some Game").mkdir(parents=True)
    (files / "Some Game" / "logo.svg").write_text(TWO_COLORS)
    (files / "mark.svg").write_text(ONE_COLOR)
    (files / "badge.svg").write_text(TWO_COLORS)
    (files / "broken.svg").write_text("not a picture")
    write_photo(files / "photo.png", 4000, 3000)

    ctypes.WinDLL("ole32").CoInitialize(None)
    limit = threading.Timer(TIME_LIMIT, app.stop)
    limit.start()
    try:
        with sync_playwright() as playwright:
            app.start()
            page = app.connect(playwright)
            page.emulate_media(color_scheme="light")
            try:
                checks = Checks(app, page, files, screenshots)
                checks.default_look()
                checks.first_icon()
                checks.looks()
                checks.folder_look()
                checks.visible_edges()
                checks.leaving()
                checks.saved_icons()
                checks.files_in_the_builder()
                checks.clipboard()
                checks.photo()
                checks.dialog()
                checks.themes_and_widths()
                assert not (app.data / "error.log").exists(), (app.data / "error.log").read_text()
            except Exception:
                if screenshots:
                    page.screenshot(path=screenshots / "failure.png")
                if (app.data / "error.log").exists():
                    print((app.data / "error.log").read_text())
                raise
    finally:
        limit.cancel()
        app.clean_up()


main()
