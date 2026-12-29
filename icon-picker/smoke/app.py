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
TITLE = "Icon Picker Dev"
# Where a right-click entry goes, in place of the one Explorer reads.
PLACES = ("Directory", r"Directory\Background", "Drive")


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
        # None leaves the app the folder named after it.
        self.data: Path | None = self.work / "AppData"
        self.classes_key = f"Software\\Icon Picker {self.work.name}"

    def start(self, argument: str = "", debugged: bool = True, command: str | None = None) -> None:
        """Started by Windows rather than from here: a terminal inside a packaged app hides what it writes to AppData from
        the elevated copy, which runs outside the package. `command` runs in place of the app, with the same surroundings."""
        command_file = self.work / "start.cmd"
        debugging = f"@set WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port={PORT}\n" if debugged else ""
        data = f"@set ICON_PICKER_APP_DATA={self.data}\n" if self.data else ""
        command = f'"{self.program}" {argument}' if command is None else command.replace("%", "%%")
        command_file.write_text(f"{debugging}{data}@set ICON_PICKER_CLASSES_KEY={self.classes_key}\n@{command}\n")
        powershell(
            "$startup = New-CimInstance -ClassName Win32_ProcessStartup -ClientOnly -Property @{ShowWindow=[uint16]0}; "
            "Invoke-CimMethod Win32_Process Create -Arguments "
            f"@{{CommandLine='cmd /c \"{command_file}\"'; ProcessStartupInformation=$startup}} | Out-Null"
        )

    def process_ids(self) -> list[int]:
        query = f"Get-CimInstance Win32_Process -Filter \"Name='{self.program.name}'\" | ? ExecutablePath -eq '{self.program}' | % ProcessId"
        return [int(line) for line in powershell(query).splitlines()]

    def entry_commands(self, name: str) -> list[str | None]:
        """What the right-click entry of that name runs on a folder, inside one and on a drive."""
        return read_registry([rf"{self.classes_key}\{place}\shell\{name}\command" for place in PLACES])

    def file_type_command(self, prog_id: str) -> str | None:
        """What a file type of the app runs, in the test's own part of the registry."""
        return read_registry([rf"{self.classes_key}\Files\Software\Classes\{prog_id}\shell\open\command"])[0]

    def write_entry(self, name: str, program: Path) -> None:
        calls = [
            f"reg CreateKey @{{sSubKeyName='{key}'}} | Out-Null; "
            f"reg SetStringValue @{{sSubKeyName='{key}'; sValueName=''; sValue='\"{program}\" \"%V\"'}} | Out-Null"
            for key in (rf"{self.classes_key}\{place}\shell\{name}\command" for place in PLACES)
        ]
        registry("; ".join(calls))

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
        delete_registry_key(self.classes_key)
        # A folder with an icon is marked read-only, which would keep it here.
        subprocess.run(["attrib", "-R", "-S", "-H", f"{self.work}\\*", "/S", "/D"], capture_output=True, check=False)
        # The web view's processes let go of their files a moment after they end.
        for _ in range(10):
            time.sleep(0.5)
            shutil.rmtree(self.work, ignore_errors=True)
            if not self.work.exists():
                break


def registry(calls: str) -> str:
    """Runs calls of `reg`, which works on the user's registry through Windows' own service: a terminal inside a packaged app
    has a private copy of it, which the app under test doesn't see."""
    return powershell(
        "$user = [uint32]2147483649; function reg($method, $values) { Invoke-CimMethod -Namespace root/default "
        f"-ClassName StdRegProv -MethodName $method -Arguments ($values + @{{hDefKey=$user}}) }}; {calls}"
    )


def read_registry(keys: list[str], name: str = "") -> list[str | None]:
    """A text of each key, or None where it isn't there."""
    listed = ",".join(f"'{key}'" for key in keys)
    calls = f"foreach ($key in {listed}) {{ '=' + (reg GetStringValue @{{sSubKeyName=$key; sValueName='{name}'}}).sValue }}"
    return [line[1:] or None for line in registry(calls).splitlines()]


def delete_registry_key(key: str) -> None:
    assert "Icon Picker " in key and "Icon Picker Dev" not in key, f"{key} isn't a test's"
    registry(
        "function remove($key) { foreach ($name in (reg EnumKey @{sSubKeyName=$key}).sNames) { remove \"$key\\$name\" }; "
        f"reg DeleteKey @{{sSubKeyName=$key}} | Out-Null }}; remove '{key}'"
    )


def wait_until(is_done, what: str, seconds: float = 20) -> None:
    deadline = time.monotonic() + seconds
    while not is_done():
        if time.monotonic() > deadline:
            raise TimeoutError(f"waited too long for {what}")
        time.sleep(0.2)


def wait_for_script(page: Page, script: str, what: str) -> None:
    """Waits for a script to give true. Playwright's own wait_for_function is stopped by the page's security policy once it has to wait."""
    wait_until(lambda: page.evaluate(script), what)


def invoke(page: Page, command: str, **arguments):
    return page.evaluate(
        "([command, arguments]) => window.__TAURI_INTERNALS__.invoke(command, arguments)", [command, arguments]
    )


def choose(page: Page, setting: str, option: str) -> None:
    """Picks an option of a setting shown as a segmented control."""
    page.get_by_role("group", name=setting, exact=True).get_by_role("button", name=option, exact=True).click()


def is_chosen(page: Page, setting: str, option: str) -> bool:
    button = page.get_by_role("group", name=setting, exact=True).get_by_role("button", name=option, exact=True)
    return button.get_attribute("aria-pressed") == "true"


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
    window = user32.FindWindowW(None, TITLE)
    scale = page.evaluate("devicePixelRatio")
    user32.SetWindowPos(window, None, 140, 120, round(760 * scale), round(540 * scale), 0x14)
    wait_until(lambda: page.evaluate("innerWidth") < 920, "the narrow window")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
