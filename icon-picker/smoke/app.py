"""Starts copies of the built app for the smoke tests, each with its own data folder, and drives their window."""

import ctypes
import shutil
import subprocess
import tempfile
import time
import urllib.request
from pathlib import Path

from playwright.sync_api import Locator, Page, Playwright

PORT = 9377


def powershell(command: str) -> str:
    arguments = ["powershell", "-NoProfile", "-Command", command]
    return subprocess.run(arguments, check=True, timeout=30, capture_output=True, text=True).stdout.strip()


class App:
    """A copy of the app in a folder of its own, so its processes and its portable data are told apart from any other."""

    def __init__(self, program: Path) -> None:
        self.work = Path(tempfile.mkdtemp(prefix="smoke-", dir=program.parent))
        self.program = self.work / "App" / program.name
        self.program.parent.mkdir()
        shutil.copy(program, self.program)
        self.data = self.work / "AppData"

    def start(self, argument: str = "", debugged: bool = True) -> None:
        """Started by Windows rather than from here: a terminal inside a packaged app hides what it writes to AppData from
        the elevated copy, which runs outside the package."""
        command_file = self.work / "start.cmd"
        debugging = f"@set WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port={PORT}\n" if debugged else ""
        command_file.write_text(f'{debugging}@set ICON_PICKER_APP_DATA={self.data}\n@"{self.program}" {argument}\n')
        powershell(
            "$startup = New-CimInstance -ClassName Win32_ProcessStartup -ClientOnly -Property @{ShowWindow=[uint16]0}; "
            "Invoke-CimMethod Win32_Process Create -Arguments "
            f"@{{CommandLine='cmd /c \"{command_file}\"'; ProcessStartupInformation=$startup}} | Out-Null"
        )

    def process_ids(self) -> list[int]:
        query = f"Get-CimInstance Win32_Process -Filter \"Name='{self.program.name}'\" | ? ExecutablePath -eq '{self.program}' | % ProcessId"
        return [int(line) for line in powershell(query).splitlines()]

    def wait_for_exit(self) -> None:
        wait_until(lambda: not self.process_ids(), "the app to exit")

    def connect(self, playwright: Playwright) -> Page:
        def is_listening() -> bool:
            try:
                return b'"type": "page"' in urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json", timeout=2).read()
            except OSError:
                return False

        wait_until(is_listening, "the window")
        browser = playwright.chromium.connect_over_cdp(f"http://127.0.0.1:{PORT}")
        page = browser.contexts[0].pages[0]
        page.set_default_timeout(10_000)
        page.wait_for_selector("nav")
        # The page asks to hear of drags as it is first drawn, and a drop sent before that is lost.
        page.wait_for_timeout(500)
        return page

    def stop(self) -> None:
        for process_id in self.process_ids():
            subprocess.run(["taskkill", "/F", "/T", "/PID", str(process_id)], capture_output=True, check=False)

    def clean_up(self) -> None:
        self.stop()
        # A folder with an icon is marked read-only, which would keep it here.
        subprocess.run(["attrib", "-R", "-S", "-H", f"{self.work}\\*", "/S", "/D"], capture_output=True, check=False)
        # The web view's processes let go of their files a moment after they end.
        for _ in range(10):
            time.sleep(0.5)
            shutil.rmtree(self.work, ignore_errors=True)
            if not self.work.exists():
                break


def wait_until(is_done, what: str, seconds: float = 20) -> None:
    deadline = time.monotonic() + seconds
    while not is_done():
        if time.monotonic() > deadline:
            raise TimeoutError(f"waited too long for {what}")
        time.sleep(0.2)


def invoke(page: Page, command: str, **arguments):
    return page.evaluate(
        "([command, arguments]) => window.__TAURI_INTERNALS__.invoke(command, arguments)", [command, arguments]
    )


def drag(page: Page, event: str, paths: list[Path], y: float = 300, x: float = 300) -> None:
    """What Tauri tells the page about a drag, without the mouse. `event` is enter, over, drop or leave."""
    scale = page.evaluate("devicePixelRatio")
    payload = {"paths": [str(path) for path in paths], "position": {"x": x * scale, "y": y * scale}}
    target = {"kind": "Webview", "label": "main"}
    invoke(page, "plugin:event|emit_to", target=target, event=f"tauri://drag-{event}", payload=payload)


def title(page: Page, folder: Path) -> Locator:
    return page.get_by_role("heading", name=str(folder), exact=True)


def open_folder(page: Page, folder: Path) -> None:
    drag(page, "drop", [folder])
    title(page, folder).wait_for()


def make_library(app: App) -> Path:
    """The test library, in the app's temporary folder."""
    library = app.work / "Library" / "Games"
    library.parent.mkdir()
    script = Path(__file__).parents[2] / "tests" / "Make-TestLibrary.ps1"
    command = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(script), "-Path", str(library)]
    subprocess.run(command, check=True, capture_output=True, timeout=60)
    return library


def make_narrow(page: Page) -> None:
    """Gives the window the least size it lets itself be dragged to."""
    user32 = ctypes.WinDLL("user32")
    user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    user32.FindWindowW.restype = ctypes.c_void_p
    user32.SetWindowPos.argtypes = [ctypes.c_void_p, ctypes.c_void_p, *[ctypes.c_int] * 4, ctypes.c_uint]
    window = user32.FindWindowW(None, "Icon Picker (Development)")
    scale = page.evaluate("devicePixelRatio")
    user32.SetWindowPos(window, None, 140, 120, round(760 * scale), round(540 * scale), 0x14)
    wait_until(lambda: page.evaluate("innerWidth") < 920, "the narrow window")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
