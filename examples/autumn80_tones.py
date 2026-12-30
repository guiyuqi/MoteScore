"""Read-only per-still colour measurements, independent of Studio's estimates.

The exact vanilla and shaded captures share command positions, not birthdays
or client lifetimes. One short list of projected pixels per tick deliberately
bounds the study to the drawing. The sample count is *not* a particle count.
"""
import json
from zipfile import ZipFile

import numpy as np

from choreo_report import VIEWS, scheduled_particles
from temporal_pixels import CONTRAST, FOV, HEIGHT, WIDTH, emissions, project, rgb

MEMORY = 40
REACH = 10
PROBE = 17
MIN_SAMPLES = 32
POINTS = tuple((i * PROBE, j * PROBE) for i in (-1, 0, 1) for j in (-1, 0, 1) if i or j)
_DISC = np.array([j * WIDTH + i for i in range(-REACH, REACH + 1)
                  for j in range(-REACH, REACH + 1) if i*i + j*j <= REACH*REACH])


def lab(rgb8):
    """Same D65 transform as src/color.rs on measured screen sRGB."""
    channels = np.asarray(rgb8, dtype=float).T / 255.
    r, g, b = np.where(channels <= .04045, channels / 12.92, ((channels + .055) / 1.055) ** 2.4)
    l = np.cbrt(.4122214708*r + .5363325363*g + .0514459929*b)
    m = np.cbrt(.2119034982*r + .6806995451*g + .1073969566*b)
    s = np.cbrt(.0883024619*r + .2817188376*g + .6299787005*b)
    return np.stack([.2104542553*l + .793617785*m - .0040720468*s,
                     1.9779984951*l - 2.428592205*m + .4505937099*s,
                     .0259040371*l + .7827717662*m - .808675766*s], axis=1)


def pixels(centers):
    """No wrap at the image edge. A shared pixel only counts once."""
    if not len(centers):
        return (np.array([], dtype=int),) * 2
    x, y = np.rint(centers).astype(int).T
    margin = PROBE + REACH
    keep = (x >= margin) & (y >= margin) & (x < WIDTH-margin) & (y < HEIGHT-margin)
    indices = np.unique((y[keep]*WIDTH + x[keep])[:, None] + _DISC)
    return np.divmod(indices, WIDTH)


def sample(frame, area):
    y, x = area
    if frame.shape != (HEIGHT, WIDTH, 3) or frame.dtype != np.uint8:
        raise ValueError("需要 1280 × 720 RGB 原图")
    if not len(y):
        return dict(pixels=0)
    bg = np.median([frame[y+v, x+u] for u, v in POINTS], axis=0)
    actual = frame[y, x]
    visible = np.max(np.abs(actual - bg), axis=1) > CONTRAST
    count = int(visible.sum())
    if count < MIN_SAMPLES:
        return dict(pixels=count)
    fg = actual[visible]
    color = lab(fg)
    contrast = np.sqrt(np.sum((color - lab(bg[visible])) ** 2, axis=1))
    r, g, b = fg.astype(np.int16).T
    warm = (r >= g) & (r - b >= 24)
    return dict(pixels=count, warm=int(warm.sum()), bright=int((color[:, 0] >= .85).sum()),
                lightness=round(float(np.median(color[:, 0])), 6),
                contrast=round(float(np.median(contrast)), 6))


def measure(folder, groups, moments):
    results = {}
    for group in groups:
        base = folder / group["name"]
        with ZipFile(base / "profile.zip") as z:
            for slot, item in zip("ABC", group["ids"]):
                key = item["id"]
                positions, _ = emissions(scheduled_particles(base, item))
                results[key] = {}
                for view in VIEWS:
                    camera = json.loads(z.read(f"{slot}/{view}/exact/camera.json"))
                    rows = results[key][view] = {}
                    for tick in moments[group["name"]]:
                        centers = [p for i in range(tick-MEMORY+1, tick+1) for p in positions.get(i, [])]
                        area = pixels(project(centers, camera) if centers else [])
                        row = rows[str(tick)] = dict(area=len(area[0]))
                        for mode, name in (("vanilla", group["folder"]), ("shader", "shaded")):
                            path = folder / "gallery" / name / key / view / f"{tick:04}.png"
                            with rgb(path) as image:
                                row[mode] = sample(np.asarray(image), area)
    return dict(format="mcfx-still-colour-v1", window=MEMORY, radius=REACH, offset=PROBE, fov=FOV,
                threshold=CONTRAST, minimum=MIN_SAMPLES, samples=results)
