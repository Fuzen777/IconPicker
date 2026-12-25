"""Drives the real window: Ctrl+V of copied files, thumbnails, scrolling, setting an icon and the administrator retry.

    python smoke/window.py <the built .exe> <a folder with many icons> [--elevate] [--drop]

The window opens for about half a minute, and the clipboard is used for a moment: text on it is put back, and with
anything else there the paste isn't tried. `--elevate` also presses Retry as Administrator, which shows Windows' prompt
unless this PC lets administrators through without one. `--drop` drags a file
onto the window with the real mouse, once nobody has used the PC for 45 seconds (drop.ps1).
"""

import ctypes
import json
import shutil
import struct
import subprocess
import sys
import tempfile
import threading
import time
from ctypes import wintypes
from pathlib import Path

from playwright.sync_api import Page, sync_playwright

PORT = 9377
TIME_LIMIT = 150
DROP_TIME_LIMIT = 480

CF_UNICODETEXT, CF_HDROP, GMEM_MOVEABLE = 13, 15, 2
user32, kernel32 = ctypes.WinDLL("user32"), ctypes.WinDLL("kernel32")
kernel32.GlobalAlloc.restype = kernel32.GlobalLock.restype = user32.GetClipboardData.restype = ctypes.c_void_p
kernel32.GlobalAlloc.argtypes = [wintypes.UINT, ctypes.c_size_t]
kernel32.GlobalLock.argtypes = kernel32.GlobalUnlock.argtypes = [ctypes.c_void_p]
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


def paste_files(page: Page, paths: list[Path], previous_text: str) -> None:
    """Copies files as Explorer does and presses Ctrl+V, then puts the clipboard's text back."""
    names = "".join(f"{path}\0" for path in paths) + "\0"
    write_clipboard(CF_HDROP, struct.pack("<IiiII", 20, 0, 0, 0, 1) + names.encode("utf-16-le"))
    try:
        page.keyboard.press("Control+KeyV")
        page.wait_for_timeout(300)
    finally:
        write_clipboard(CF_UNICODETEXT, f"{previous_text}\0".encode("utf-16-le") if previous_text else b"")


def candidate_count(page: Page) -> int:
    return page.evaluate("window.__TAURI_INTERNALS__.invoke('current_view').then((view) => view.candidates.length)")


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
  while (last - start < 6000) {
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
    framesPerSecond: +(frames.length / 6).toFixed(1), median: at(0.5), slowest1Percent: at(0.99),
    longest: at(0.9999), scrolled: Math.round(list.scrollTop),
    unreadyShare: +(unready.reduce((a, b) => a + b, 0) / unready.length).toFixed(3), settledAfter: Math.round(settled),
    elementCount: document.querySelectorAll('*').length,
  };
}"""


def run_checks(page: Page, many_icons: Path, folder: Path, elevate: bool) -> None:
    page.wait_for_selector("text=No Folder Open", timeout=15_000)
    assert page.evaluate("window.__TAURI_INTERNALS__.invoke('is_window_elevated')") is False
    print("window: not elevated")

    previous_text = read_clipboard_text()
    if previous_text is None:
        print("paste: NOT TESTED, the clipboard holds something that can't be put back")
        page.evaluate("path => window.__TAURI_INTERNALS__.invoke('open_paths', { paths: [path] })", str(folder))
        page.reload()
    else:
        paste_files(page, [folder], previous_text)
    page.wait_for_selector(f"text={folder}")
    before = candidate_count(page)
    if previous_text is not None:
        paste_files(page, [folder / "extra" / "added.svg", folder / "notes.txt"], previous_text)
        page.wait_for_selector("text=added.svg")
        assert candidate_count(page) == before + 1
        print("paste: a copied folder opens, a copied icon file is added, a text file is ignored")

    page.click("text=added.svg") if previous_text is not None else page.click("[role=option]")
    page.click("text=Set Icon")
    page.wait_for_selector("text=Copied Icon")
    assert (folder / "folder-icon.ico").is_file()
    page.click("text=Remove Icon")
    page.wait_for_selector("text=No Icon")
    assert not (folder / "folder-icon.ico").exists()
    print("folder icon: set and removed from the window")

    identity = subprocess.run(["whoami"], capture_output=True, text=True, check=True).stdout.strip()
    permissions = ["/inheritance:r", "/grant:r", "*S-1-5-32-544:(OI)(CI)F", "/grant:r", f"{identity}:(OI)(CI)RX"]
    subprocess.run(["icacls", str(folder), *permissions], check=True, capture_output=True)
    try:
        page.click("text=Set Icon")
        page.wait_for_selector("text=Windows refused access to this folder.")
        assert not (folder / "folder-icon.ico").exists()
        print("protected folder: refused, and the retry is offered")
        if elevate:
            page.click("text=Retry as Administrator")
            page.wait_for_selector("text=Copied Icon", timeout=60_000)
            assert (folder / "folder-icon.ico").is_file()
            assert page.evaluate("window.__TAURI_INTERNALS__.invoke('is_window_elevated')") is False
            print("protected folder: icon set through the elevated copy, the window still not elevated")
            page.click("text=Remove Icon")
            page.click("text=Retry as Administrator")
            page.wait_for_selector("text=No Icon", timeout=60_000)
            assert not (folder / "folder-icon.ico").exists()
            print("protected folder: icon removed through the elevated copy")
    finally:
        subprocess.run(["icacls", str(folder), "/reset", "/T"], check=True, capture_output=True)

    start = time.monotonic()
    page.evaluate("path => window.__TAURI_INTERNALS__.invoke('open_paths', { paths: [path] })", str(many_icons))
    print(f"grid: {candidate_count(page)} icons listed in {time.monotonic() - start:.1f} s")
    page.reload()
    page.wait_for_selector("[role=option] img")
    for speed in (1500, 6000):
        print(f"grid at {speed} px/s:", json.dumps(page.evaluate(SCROLL, speed)))


def check_drop(page: Page, folder: Path) -> None:
    script = Path(__file__).with_name("drop.ps1")
    added = folder.parent / "dropped.svg"
    shutil.copy(folder / "logo.svg", added)
    page.evaluate("path => window.__TAURI_INTERNALS__.invoke('open_paths', { paths: [path] })", str(folder))
    page.reload()
    page.wait_for_selector("text=logo.svg")
    page.evaluate("""() => {
      window.sawOverlay = false;
      new MutationObserver(() => { window.sawOverlay ||= document.body.innerText.includes('Drop to Open') })
        .observe(document.body, { childList: true, subtree: true });
    }""")
    command = ["powershell", "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", str(script), "Icon Picker Prototype", str(added)]
    result = subprocess.run(command, capture_output=True, text=True, timeout=DROP_TIME_LIMIT)
    print("drop:", result.stdout.strip() or result.stderr.strip())
    if result.stdout.startswith("dropped"):
        page.wait_for_selector("text=dropped.svg")
        assert page.evaluate("window.sawOverlay")
        print("drop: the window showed where to drop, and the file was added")


def main() -> None:
    drop = "--drop" in sys.argv
    program, many_icons, elevate = Path(sys.argv[1]).resolve(), Path(sys.argv[2]), "--elevate" in sys.argv
    work = Path(tempfile.mkdtemp(prefix="smoke-", dir=program.parent))
    folder = work / "Game"
    (folder / "extra").mkdir(parents=True)
    picture = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="5" fill="#1e90ff"/></svg>'
    (folder / "logo.svg").write_text(picture)
    (folder / "extra" / "added.svg").write_text(picture)
    (folder / "notes.txt").write_text("not an icon")

    # Started by Windows rather than from here: a terminal inside a packaged app hides what it writes to AppData from the
    # elevated copy, which runs outside the package.
    command_file = work / "start.cmd"
    command_file.write_text(
        f"@set WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port={PORT}\n"
        f"@set WEBVIEW2_USER_DATA_FOLDER={work / 'WebView2'}\n"
        f'@"{program}"\n'
    )
    create = f"Invoke-CimMethod Win32_Process Create -Arguments @{{CommandLine='cmd /c \"{command_file}\"'}} | % ProcessId"
    started = subprocess.run(["powershell", "-NoProfile", "-Command", create], check=True, timeout=30, capture_output=True)
    process_id = str(int(started.stdout))

    def stop() -> None:
        subprocess.run(["taskkill", "/F", "/T", "/PID", process_id], capture_output=True, check=False)

    limit = threading.Timer(TIME_LIMIT + (DROP_TIME_LIMIT if drop else 0), stop)
    limit.start()
    try:
        with sync_playwright() as playwright:
            for attempt in range(40):
                try:
                    browser = playwright.chromium.connect_over_cdp(f"http://127.0.0.1:{PORT}")
                    break
                except Exception:
                    if attempt == 39:
                        raise
                    time.sleep(0.5)
            page = browser.contexts[0].pages[0]
            page.set_default_timeout(10_000)
            run_checks(page, many_icons, folder, elevate)
            if drop:
                check_drop(page, folder)
    finally:
        limit.cancel()
        stop()
        # The web view's processes let go of their files a moment after they end.
        for _ in range(10):
            time.sleep(0.5)
            shutil.rmtree(work, ignore_errors=True)
            if not work.exists():
                break


main()
