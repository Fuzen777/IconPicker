"""Draws a list of SVGs with Edge, the reference both renderers are compared with. See ../README.md."""

import base64
import sys
from pathlib import Path

import numpy
from playwright.sync_api import sync_playwright

DRAW = """async ([files, size]) => {
  const canvas = new OffscreenCanvas(size, size);
  const context = canvas.getContext('2d', { willReadFrequently: true });
  const drawn = [];
  for (const file of files) {
    context.clearRect(0, 0, size, size);
    let status = 'Drawn';
    try {
      const bytes = Uint8Array.from(atob(file), (character) => character.charCodeAt(0));
      const image = new Image();
      // Not a blob: address, which would keep a canvas that drew a <foreignObject> from being read.
      image.src = `data:image/svg+xml;base64,${file}`;
      await image.decode();
      let width = image.naturalWidth, height = image.naturalHeight;
      const root = new DOMParser().parseFromString(new TextDecoder().decode(bytes), 'image/svg+xml').documentElement;
      const box = (root.getAttribute('viewBox') ?? '').trim().split(/[\\s,]+/).map(Number);
      if (!(root.hasAttribute('width') && root.hasAttribute('height')) && box.length === 4 && box[2] > 0 && box[3] > 0) { width = box[2]; height = box[3]; }
      const scale = Math.min(size / width, size / height);
      context.drawImage(image, (size - width * scale) / 2, (size - height * scale) / 2, width * scale, height * scale);
    } catch { status = 'Unreadable'; }
    const pixels = new Uint8Array(context.getImageData(0, 0, size, size).data.buffer);
    let binary = '';
    for (let offset = 0; offset < pixels.length; offset += 32768) {
      binary += String.fromCharCode(...pixels.subarray(offset, offset + 32768));
    }
    drawn.push([status, btoa(binary)]);
  }
  return drawn;
}"""


def main() -> None:
    list_path, size, output = sys.argv[1], int(sys.argv[2]), sys.argv[3]
    paths = Path(list_path).read_text("utf-8").splitlines()
    with sync_playwright() as playwright, open(f"{output}.rgba", "wb") as pixel_file, open(f"{output}.tsv", "w") as result_file:
        browser = playwright.chromium.launch(channel="msedge")
        page = browser.new_page()
        page.set_default_timeout(60_000)
        for start in range(0, len(paths), 40):
            files = [base64.b64encode(Path(path).read_bytes()).decode() for path in paths[start : start + 40]]
            for status, data in page.evaluate(DRAW, [files, size]):
                pixels = numpy.frombuffer(base64.b64decode(data), numpy.uint8).reshape(-1, 4).astype(numpy.uint16)
                # Premultiplied, as both renderers give them.
                pixels[:, :3] = (pixels[:, :3] * pixels[:, 3:] + 127) // 255
                pixel_file.write(pixels.astype(numpy.uint8).tobytes())
                result_file.write(f"{status}\n")
        browser.close()


main()
