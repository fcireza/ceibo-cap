#!/usr/bin/env python3
"""Single source of truth for the Ceibo Cap brand: builds every logo asset from one geometry.

Mark F: C-shaped petals, only a few degrees apart and increasingly transparent, like trailing
shadows from one base point; the record dot sits at that base.

Usage: python3 brand/gen_assets.py          (writes brand/svg and brand/png)
Rasterizing needs Google Chrome (headless). Outputs are committed so the apps do not depend on it.
"""
import math, pathlib, subprocess, sys, tempfile, struct, zlib

ROOT = pathlib.Path(__file__).resolve().parent
SVG, PNG = ROOT / "svg", ROOT / "png"
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
BLADE = "M0 0C-30 -16 -36 -52 -9 -76C-24 -50 -17 -22 0 0Z"
BASE = (50, 90)  # shared base point in the 100x100 design box

# (rotation in degrees from the front petal, opacity, gradient id)
FULL = [(44, .35, "g1"), (33, .5, "g1"), (22, .65, "g2"), (11, .8, "g1"), (0, 1, "g2")]
LITE = [(22, .55, "g1"), (11, .78, "g2"), (0, 1, "g1")]      # 3 petals for 16-22 px
GRAD = ('<defs><linearGradient id="g1" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ff7a3a"/><stop offset=".55" stop-color="#ec3a22"/><stop offset="1" stop-color="#b8161c"/></linearGradient>'
        '<linearGradient id="g2" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffb04a"/><stop offset=".6" stop-color="#ff6a2c"/><stop offset="1" stop-color="#e8351e"/></linearGradient></defs>')
GRAY = "#8e8e93"
RED, RING = "#d4121a", "#ffffff"


def _blade_points(rot):
    """Sampled outline of one petal after rotation about the base (for the bounding box)."""
    segs = [((0, 0), (-30, -16), (-36, -52), (-9, -76)), ((-9, -76), (-24, -50), (-17, -22), (0, 0))]
    a = math.radians(rot)
    pts = []
    for p0, p1, p2, p3 in segs:
        for i in range(21):
            t = i / 20
            x = sum(c * w for c, w in zip((p0[0], p1[0], p2[0], p3[0]), ((1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t ** 3)))
            y = sum(c * w for c, w in zip((p0[1], p1[1], p2[1], p3[1]), ((1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t ** 3)))
            pts.append((BASE[0] + x * math.cos(a) - y * math.sin(a), BASE[1] + x * math.sin(a) + y * math.cos(a)))
    return pts


def layout(layers, shift, dot_r):
    """Rotation offset that centres the bunch, and a square viewBox that fits it with a margin."""
    pts = [p for rot, *_ in layers for p in _blade_points(rot - shift)]
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]
    x0, x1, y0, y1 = min(xs) - dot_r, max(xs) + dot_r, min(ys) - dot_r, max(ys) + dot_r
    side = max(x1 - x0, y1 - y0) * 1.12
    return (x0 + x1) / 2 - side / 2, (y0 + y1) / 2 - side / 2, side


def mark(layers, mode, dot_r, shift):
    """SVG <g> of the mark. mode: color | gray."""
    out = [f'<g transform="translate({BASE[0]} {BASE[1]})">']
    for rot, op, g in layers:
        fill = f"url(#{g})" if mode == "color" else GRAY
        out.append(f'<path d="{BLADE}" fill="{fill}" fill-opacity="{op}" transform="rotate({rot - shift})"/>')
    if mode == "color":
        out.append(f'<circle r="{dot_r}" cy="-1" fill="{RED}" stroke="{RING}" stroke-width="{max(dot_r * .38, 1.6):.2f}"/>')
    elif dot_r:
        out.append(f'<circle r="{dot_r}" cy="-1" fill="{GRAY}"/>')
    out.append("</g>")
    return "".join(out)


def svg_icon(layers, mode, dot_r, shift, size=None, bg=None):
    x, y, s = layout(layers, shift, dot_r)
    wh = f' width="{size}" height="{size}"' if size else ""
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x:.2f} {y:.2f} {s:.2f} {s:.2f}"{wh}>{GRAD}{bg or ""}{mark(layers, mode, dot_r, shift)}</svg>'


def app_icon_svg():
    """Dark squircle tile with the colored mark, 1024 box."""
    x, y, s = layout(FULL, 22, 5)
    k = 1024 * .60 / s
    tx, ty = 512 - (x + s / 2) * k, 512 - (y + s / 2) * k
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">'
            + GRAD + '<defs><linearGradient id="tile" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2c2f3b"/><stop offset="1" stop-color="#12141a"/></linearGradient></defs>'
            + '<rect x="40" y="40" width="944" height="944" rx="212" fill="url(#tile)"/>'
            + f'<g transform="translate({tx:.1f} {ty:.1f}) scale({k:.4f})">{mark(FULL, "color", 5, 22)}</g></svg>')


def banner_svg():
    x, y, s = layout(FULL, 22, 5)
    k = 236 / s
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 320" width="1280" height="320" role="img" aria-label="Ceibo Cap, grabador de pantalla de un clic">'
            + GRAD + '<defs><linearGradient id="bgb" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#14161d"/><stop offset=".7" stop-color="#2a1514"/><stop offset="1" stop-color="#3a1b12"/></linearGradient></defs>'
            + '<rect width="1280" height="320" rx="28" fill="url(#bgb)"/>'
            + f'<g transform="translate({84 - x * k:.1f} {42 - y * k:.1f}) scale({k:.4f})">{mark(FULL, "color", 5, 22)}</g>'
            + f'<g transform="translate({1010 - x * k * 1.6:.1f} {-10 - y * k * 1.6:.1f}) scale({k * 1.6:.4f})" opacity=".10">{mark(FULL, "gray", 0, 22).replace(GRAY, "#ffffff")}</g>'
            + '<text x="330" y="168" fill="#fff" font-family="ui-rounded,\'SF Pro Rounded\',Nunito,\'Segoe UI\',system-ui,sans-serif" font-size="104" font-weight="800" letter-spacing="-2">Ceibo Cap</text>'
            + '<text x="334" y="222" fill="#e9d6cf" font-family="-apple-system,\'SF Pro Text\',\'Segoe UI\',system-ui,sans-serif" font-size="32">Grabador de pantalla de un clic</text>'
            + '<text x="334" y="268" fill="#cdb5ac" font-family="-apple-system,\'SF Pro Text\',\'Segoe UI\',system-ui,sans-serif" font-size="22">macOS · Windows · Linux · sin cuentas, sin nube</text></svg>')


def banner_mobile_svg():
    """Portrait-ish banner for phones: mark on top, name and subtitle centered (900x600)."""
    x, y, side = layout(FULL, 22, 5)
    k = 250 / side
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 900 600" width="900" height="600" role="img" aria-label="Ceibo Cap, grabador de pantalla de un clic">'
            + GRAD + '<defs><linearGradient id="bgm" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#14161d"/><stop offset=".7" stop-color="#2a1514"/><stop offset="1" stop-color="#3a1b12"/></linearGradient></defs>'
            + '<rect width="900" height="600" rx="28" fill="url(#bgm)"/>'
            + f'<g transform="translate({450 - (x + side / 2) * k:.1f} {40 - y * k:.1f}) scale({k:.4f})">{mark(FULL, "color", 5, 22)}</g>'
            + '<text x="450" y="398" text-anchor="middle" fill="#fff" font-family="ui-rounded,\'SF Pro Rounded\',Nunito,\'Segoe UI\',system-ui,sans-serif" font-size="92" font-weight="800" letter-spacing="-2">Ceibo Cap</text>'
            + '<text x="450" y="458" text-anchor="middle" fill="#e9d6cf" font-family="-apple-system,\'SF Pro Text\',\'Segoe UI\',system-ui,sans-serif" font-size="30">Grabador de pantalla de un clic</text>'
            + '<text x="450" y="512" text-anchor="middle" fill="#cdb5ac" font-family="-apple-system,\'SF Pro Text\',\'Segoe UI\',system-ui,sans-serif" font-size="22">macOS · Windows · Linux</text>'
            + '<text x="450" y="548" text-anchor="middle" fill="#cdb5ac" font-family="-apple-system,\'SF Pro Text\',\'Segoe UI\',system-ui,sans-serif" font-size="22">sin cuentas, sin nube</text></svg>')


def raster(svg_text, w, h, out, transparent=True):
    with tempfile.TemporaryDirectory() as d:
        page = pathlib.Path(d) / "p.html"
        styled = svg_text.replace("<svg ", '<svg style="display:block;width:%dpx;height:%dpx" ' % (w, h), 1)
        page.write_text('<!doctype html><meta charset="utf-8"><body style="margin:0;background:transparent">' + styled + "</body>")
        subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1",
                        f"--window-size={w},{h}", "--default-background-color=00000000", f"--screenshot={out}", f"file://{page}"],
                       check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def ico(pngs, out):
    """ICO with PNG payloads (supported since Windows Vista)."""
    data = [pathlib.Path(p).read_bytes() for p in pngs]
    sizes = [struct.unpack(">II", d[16:24])[0] for d in data]
    head = struct.pack("<HHH", 0, 1, len(data))
    offset = 6 + 16 * len(data)
    entries = b""
    for d, sz in zip(data, sizes):
        entries += struct.pack("<BBBBHHII", sz % 256, sz % 256, 0, 0, 1, 32, len(d), offset)
        offset += len(d)
    pathlib.Path(out).write_bytes(head + entries + b"".join(data))


def main():
    SVG.mkdir(exist_ok=True); PNG.mkdir(exist_ok=True)
    files = {
        "mark-color.svg": svg_icon(FULL, "color", 5, 22),
        "mark-gray.svg": svg_icon(FULL, "gray", 0, 22),
        "menubar-idle.svg": svg_icon(LITE, "gray", 8, 11),
        "menubar-recording.svg": svg_icon(LITE, "color", 8, 11),
        "app-icon.svg": app_icon_svg(),
        "banner.svg": banner_svg(),
        "banner-mobile.svg": banner_mobile_svg(),
    }
    for name, text in files.items():
        (SVG / name).write_text(text)
    if not pathlib.Path(CHROME).exists():
        print("Chrome not found: SVGs written, PNGs skipped"); return
    # menu bar and tray (transparent): 1x/2x for macOS, 32/64 for the Tauri tray
    for state in ("idle", "recording"):
        s = (SVG / f"menubar-{state}.svg").read_text()
        raster(s, 18, 18, PNG / f"menubar-{state}.png")
        raster(s, 36, 36, PNG / f"menubar-{state}@2x.png")
        raster(s, 32, 32, PNG / f"tray-{state}.png")
        raster(s, 64, 64, PNG / f"tray-{state}@2x.png")
    app = (SVG / "app-icon.svg").read_text()
    for n in (16, 32, 48, 64, 128, 256, 512, 1024):
        raster(app, n, n, PNG / f"app-icon-{n}.png")
    raster((SVG / "banner.svg").read_text(), 1280, 320, PNG / "banner.png")
    raster((SVG / "banner.svg").read_text(), 2560, 640, PNG / "banner@2x.png")
    raster((SVG / "banner-mobile.svg").read_text(), 900, 600, PNG / "banner-mobile.png")
    raster((SVG / "banner-mobile.svg").read_text(), 1800, 1200, PNG / "banner-mobile@2x.png")
    ico([PNG / f"app-icon-{n}.png" for n in (16, 32, 48, 64, 128, 256)], PNG / "app-icon.ico")
    print("done:", ", ".join(sorted(p.name for p in PNG.iterdir()))[:300])


if __name__ == "__main__":
    main()
