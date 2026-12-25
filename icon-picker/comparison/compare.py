"""Compares both renderers' drawings with Edge's: `compare.py <folder> <size>`. See ../README.md."""

import sys
from pathlib import Path

import numpy

ALPHA = 3
# A pixel is off when a channel differs from Edge's by more than this, away from any edge Edge would draw there.
TOLERANCE = 40
# Shapes placed a fraction of a pixel apart differ along every outline, so a drawing is wrong only past this share of pixels.
WRONG_SHARE = 0.02


def load(folder: Path, name: str, size: int):
    results = [line.split("\t") for line in (folder / f"{name}{size}.tsv").read_text().splitlines()]
    pixels = numpy.memmap(folder / f"{name}{size}.rgba", numpy.uint8, "r").reshape(len(results), size, size, 4)
    return results, pixels


def off_share(drawing, reference) -> float:
    """The share of pixels that match neither the reference pixel nor anything between its neighbours."""
    drawing, reference = drawing.astype(numpy.int16), reference.astype(numpy.int16)
    padded = numpy.pad(reference, ((1, 1), (1, 1), (0, 0)), "edge")
    height, width = reference.shape[:2]
    shifted = numpy.stack([padded[y : y + height, x : x + width] for y in range(3) for x in range(3)])
    too_low = drawing < shifted.min(0) - TOLERANCE
    too_high = drawing > shifted.max(0) + TOLERANCE
    return float((too_low | too_high).any(2).mean())


def main() -> None:
    folder, size = Path(sys.argv[1]), int(sys.argv[2])
    paths = (folder / "all.txt").read_text("utf-8").splitlines()
    edge_results, edge = load(folder, "edge", size)
    wrong, empty = {}, {}
    for name in ("rust", "skia"):
        results, pixels = load(folder, name, size)
        times = numpy.array([float(result[2]) for result in results])
        shares = numpy.array([off_share(pixels[index], edge[index]) for index in range(len(paths))])
        numpy.save(folder / f"{name}{size}-shares.npy", shares)
        wrong[name] = {index for index in range(len(paths)) if shares[index] > WRONG_SHARE}
        empty[name] = {index for index, result in enumerate(results) if result[0] != "Drawn"}
        statuses = {status: sum(result[0] == status for result in results) for status in ("Drawn", "Empty", "Unreadable", "Refused")}
        print(f"{name}: {len(wrong[name])} of {len(paths)} differ from Edge, {statuses}")
        print(f"  time: median {numpy.median(times):.2f} ms, 95% {numpy.percentile(times, 95):.2f}, longest {times.max():.0f}, total {times.sum() / 1000:.1f} s")
    print("Edge couldn't read", sum(result[0] != "Drawn" for result in edge_results))
    print("only rust differs", len(wrong["rust"] - wrong["skia"]), "| only skia differs", len(wrong["skia"] - wrong["rust"]))
    print("only rust draws nothing", len(empty["rust"] - empty["skia"]), "| only skia draws nothing", len(empty["skia"] - empty["rust"]))
    with open(folder / f"differences{size}.txt", "w", encoding="utf-8") as report:
        for label, indexes in (("rust only", wrong["rust"] - wrong["skia"]), ("both", wrong["rust"] & wrong["skia"]), ("skia only", wrong["skia"] - wrong["rust"])):
            for index in sorted(indexes):
                report.write(f"{label}\t{index}\t{paths[index]}\n")


main()
