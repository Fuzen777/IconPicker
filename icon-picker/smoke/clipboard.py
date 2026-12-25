"""Puts something on the clipboard, pastes it into the page, and puts the text that was there back."""

import ctypes
import struct
import time
from ctypes import wintypes
from pathlib import Path

from playwright.sync_api import Page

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
