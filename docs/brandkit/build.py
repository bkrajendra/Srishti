"""Builds the Srishti brand kit: logos, palette files, video cards, guides, the logo animation and previews.

    python docs/brandkit/build.py            # everything, about a minute
    python docs/brandkit/build.py cards      # only some parts: logo palette cards guides sting previews

Edit video/cards.json to change the words on the cards, or palette/palette.json to change a colour, and run it
again. Needs Pillow, ffmpeg on the PATH (for the animation) and Chrome or Edge (set BROWSER to use another).
The mark comes from the numbers in assets/logo/build.py, the same as the Unity client's loading screen.
"""
import html
import importlib.util
import json
import math
import os
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
LOGO, PALETTE, VIDEO = HERE / "logo", HERE / "palette", HERE / "video"
PARTS = ("logo", "palette", "cards", "guides", "sting", "previews")

spec = importlib.util.spec_from_file_location("srishti_mark", ROOT / "assets/logo/build.py")
mark = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mark)

COLOURS = {c["id"]: c["hex"] for c in json.loads((PALETTE / "palette.json").read_text("utf-8"))["colours"]}
WIDE, TALL = (1920, 1080), (1080, 1920)
# left, top, right, bottom that platform buttons and captions leave free (see video/specs.md)
SAFE = {WIDE: (96, 54, 1824, 1026), TALL: (60, 220, 960, 1500)}


# ---------------------------------------------------------------- the mark as SVG, on a grid of radius 100

def hexa(c):
    return "#%02x%02x%02x" % tuple(c)


def leaf(i):
    """Angle in degrees and colour of leaf i, in the order in which they grow (Logo.cs)."""
    up, t = (mark.LEAVES - i) // 2, i / (mark.LEAVES - 1)
    colour = mark.mix(mark.GREEN, mark.LIME, t * 2) if t < 0.5 else mark.mix(mark.LIME, mark.YELLOW, t * 2 - 1)
    return (-1 if i % 2 == 0 else 1) * up * 360 / mark.LEAVES, colour


def mark_svg(one=None, gap=None):
    """The mark round 0,0. one: a single colour for everything. gap: colour of the rim round the drop."""
    foot, reach, side = -100 * mark.FOOT, 100 * (mark.TIP - mark.FOOT), 100 * mark.WIDTH / 2 / 0.75
    p = lambda u, v: f"{u * side:.2f} {foot - v * reach:.2f}"
    left = f"M{p(0, 0)}C{p(-1.1, .22)} {p(-.9, .72)} {p(0, 1)}"
    right = f"M{p(0, 1)}C{p(.9, .72)} {p(1.1, .22)} {p(0, 0)}"
    both = f"{left}C{p(.9, .72)} {p(1.1, .22)} {p(0, 0)}Z"
    out = []
    for i in range(mark.LEAVES):
        angle, colour = leaf(i)
        if one:
            body = f'<path d="{both}" fill="{one}"/>'
        else:
            body = (f'<path d="{both}" fill="{hexa(mark.darker(colour))}"/><path d="{left}Z" fill="{hexa(colour)}"/>'
                    f'<path d="M{p(0, .1)}L{p(0, .9)}" stroke="{hexa(mark.mix(colour, mark.DARK, .4))}" stroke-width="1.4"/>')
        out.append(f'<g transform="rotate({angle:.3f})">{body}</g>')
    s = 100 * mark.DROP_SCALE
    drop = '<path d="M32 12c6 10 14 14 14 24a14 14 0 0 1-28 0c0-10 8-14 14-24z"'
    place = f'<g transform="scale({s:.3f}) translate(-{mark.DROP_MIDDLE[0]} -{mark.DROP_MIDDLE[1]})">'
    if one:
        # Cut the rim out of the leaves so that one colour still shows the drop.
        hole = f'<mask id="rim"><rect x="-110" y="-110" width="220" height="220" fill="#fff"/>{place}{drop} fill="#000" stroke="#000" stroke-width="5"/></g></mask>'
        # Leaves overlap near the foot; thin lines between them keep them apart.
        lines = "".join(f'<path transform="rotate({leaf(i)[0]:.3f})" d="{both}" fill="none" stroke="#000" stroke-width="2.4"/>' for i in range(mark.LEAVES))
        hole = hole.replace("</mask>", lines + "</mask>")
        return f'<defs>{hole}</defs><g mask="url(#rim)">{"".join(out)}</g>{place}{drop} fill="{one}"/></g>'
    return "".join(out) + f'{place}{drop} fill="{COLOURS["sun"]}" stroke="{gap or hexa(mark.DARK)}" stroke-width="5" paint-order="stroke"/></g>'


# The word, drawn by us as round strokes: baseline 0, x-height 50, capital height 74. No font is used.
WORD = ("M42 -61C37 -69 30 -73.500 21.500 -73.500C10.500 -73.500 2 -67 2 -56.500C2 -45.500 11 -41.500 22.500 -38.500C35 -35 44.500 -31 44.500 -19C44.500 -7.500 35 0 22.500 0C12.500 0 4 -4.500 0 -12.500"
        "M66 0V-50M66 -28C66 -42 73 -50.500 85 -50.500"
        "M103 0V-50"
        "M150 -40.500C146.500 -47 141 -50.500 134.500 -50.500C126.500 -50.500 120.500 -46 120.500 -38.500C120.500 -30.500 127.500 -28.500 135.500 -26.500C144.500 -24 151.500 -21 151.500 -12.500C151.500 -4.500 145 0 136 0C128 0 121.500 -3.500 118.500 -10"
        "M172 0V-76M172 -28C172 -41 179.500 -50.500 190.500 -50.500C201.500 -50.500 207 -43 207 -31V0"
        "M232 -68V-15C232 -5 237 0 245 0H250M221 -49H249"
        "M270 0V-50")
DOTS = (103, 270)  # the dots of the two i's are small drops, as in the mark
WORD_W, STROKE = 270, 12.5


def word_svg(ink, dot):
    drops = "".join(f'<path transform="translate({x} -70) scale(.54) translate(-32 -33)" d="M32 12c6 10 14 14 14 24a14 14 0 0 1-28 0c0-10 8-14 14-24z" fill="{dot}"/>' for x in DOTS)
    return f'<path d="{WORD}" fill="none" stroke="{ink}" stroke-width="{STROKE}" stroke-linecap="round" stroke-linejoin="round"/>{drops}'


def svg(box, body, title="Srishti"):
    x, y, w, h = box
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {w} {h}" role="img" aria-label="{title}"><title>{title}</title>{body}</svg>\n'


def logos():
    """name -> (svg, pixel width of the PNG)"""
    dark, light, sun = COLOURS["night"], COLOURS["ink"], COLOURS["sun"]
    white, black = "#ffffff", COLOURS["accent-ink"]
    disc = f'<circle r="116.300" fill="{dark}"/>'
    m = (-104, -104, 208, 208)
    out = {
        "mark-color": (svg(m, mark_svg()), 1024),
        "mark-color-disc": (svg((-116.3, -116.3, 232.6, 232.6), disc + mark_svg()), 1024),
        "mark-white": (svg(m, mark_svg(white)), 1024),
        "mark-black": (svg(m, mark_svg(black)), 1024),
        "drop": (svg((14, 9, 36, 44), f'<path d="M32 12c6 10 14 14 14 24a14 14 0 0 1-28 0c0-10 8-14 14-24z" fill="{sun}"/>'), 512),
    }
    for name, ink, dot, one in (("on-dark", light, sun, None), ("on-light", black, hexa(mark.darker(mark.YELLOW)), None),
                                ("white", white, white, white), ("black", black, black, black)):
        word = word_svg(ink, dot)
        out[f"wordmark-{name}"] = (svg((-12, -90, WORD_W + 26, 102), word), 1600)
        out[f"lockup-horizontal-{name}"] = (svg((-104, -104, 592, 208), mark_svg(one) + f'<g transform="translate(140 46) scale(1.22)">{word}</g>'), 2000)
        out[f"lockup-stacked-{name}"] = (svg((-150, -110, 300, 326), mark_svg(one) + f'<g transform="translate(-101 186) scale(.75)">{word}</g>'), 1200)
    return out


# ---------------------------------------------------------------- drawing pages with a browser

def browser():
    names = [os.environ.get("BROWSER"), shutil.which("chrome"), shutil.which("google-chrome"), shutil.which("chromium"),
             r"C:\Program Files\Google\Chrome\Application\chrome.exe", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
             "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/opt/pw-browsers/chromium"]
    found = next((n for n in names if n and Path(n).exists()), None)
    return found or sys.exit("No Chrome or Edge found; set BROWSER to its path")


def shoot(jobs):
    """jobs: (page html, size, png path). Draws each on a clear background, four at a time."""
    exe = browser()

    def one(job):
        page, (w, h), out = job
        out.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
            source, shot = Path(tmp, "page.html"), Path(tmp, "shot.png")
            source.write_text(page, "utf-8")
            subprocess.run([exe, "--headless=new", "--disable-gpu", "--no-first-run", "--hide-scrollbars", "--force-device-scale-factor=1",
                            f"--user-data-dir={tmp}/profile", "--default-background-color=00000000", f"--window-size={w},{h + 200}",
                            f"--screenshot={shot}", source.as_uri()], check=True, capture_output=True, timeout=60)
            # A window's inside can be shorter than asked for, so it is drawn taller and cut.
            Image.open(shot).convert("RGBA").crop((0, 0, w, h)).save(out, optimize=True)
        return out

    with ThreadPoolExecutor(4) as pool:
        for out in pool.map(one, jobs):
            print("  ", out.relative_to(HERE).as_posix())


def build_logo():
    jobs = []
    for name, (text, width) in logos().items():
        (LOGO / "svg").mkdir(parents=True, exist_ok=True)
        (LOGO / "svg" / f"{name}.svg").write_text(text, "utf-8", newline="\n")
        w, h = (float(v) for v in text.split('viewBox="')[1].split('"')[0].split()[2:])
        size = (width, round(width * h / w))
        jobs.append((f"<style>*{{margin:0}}svg{{display:block;width:{size[0]}px;height:{size[1]}px}}</style>{text}", size, LOGO / "png" / f"{name}.png"))
    shoot(jobs)


# ---------------------------------------------------------------- palette

def build_palette():
    data = json.loads((PALETTE / "palette.json").read_text("utf-8"))
    colours = data["colours"]
    rgb = lambda h: tuple(int(h[i:i + 2], 16) for i in (1, 3, 5))
    css = "/* Made by build.py from palette.json. */\n:root {\n" + "".join(f"  --srishti-{c['id']}: {c['hex']}; /* {c['use']} */\n" for c in colours) + "}\n"
    (PALETTE / "palette.css").write_text(css, "utf-8", newline="\n")
    gpl = "GIMP Palette\nName: Srishti\nColumns: 4\n#\n" + "".join("%3d %3d %3d\t%s\n" % (*rgb(c["hex"]), c["name"]) for c in colours)
    (PALETTE / "palette.gpl").write_text(gpl, "utf-8", newline="\n")
    tiles = ""
    for c in colours:
        r, g, b = rgb(c["hex"])
        ink = COLOURS["accent-ink"] if 0.299 * r + 0.587 * g + 0.114 * b > 120 else COLOURS["ink"]
        tiles += f'<div style="background:{c["hex"]};color:{ink}"><b>{c["name"]}</b><code>{c["hex"]}</code><code>{r}, {g}, {b}</code><p>{html.escape(c["use"])}</p></div>'
    page = f"""<style>{BASE} body{{width:1600px;height:900px;background:{COLOURS['night-deep']};display:grid;grid-template-columns:repeat(5,1fr);gap:16px;padding:32px;box-sizing:border-box}}
    div{{border-radius:24px;padding:22px;display:flex;flex-direction:column;gap:3px;border:1px solid rgb(255 255 255/.14)}} b{{font-size:25px}} code{{font:16px Consolas,monospace}} p{{margin-top:auto;font-size:16px;line-height:1.3}}</style>{tiles}"""
    shoot([(page, (1600, 900), PALETTE / "palette.png")])


# ---------------------------------------------------------------- cards

BASE = """*{box-sizing:border-box;margin:0} html,body{overflow:hidden;background:transparent}
body{position:relative;font-family:"Segoe UI",Inter,system-ui,sans-serif;color:#f5f5f4;-webkit-font-smoothing:antialiased}
"""


def inline(name):
    return logos()[name][0]


def accent(text):
    """*word* turns yellow."""
    parts = html.escape(text).split("*")
    return "".join(f"<em>{p}</em>" if i % 2 else p for i, p in enumerate(parts)).replace("\n", "<br>")


def card_page(card, size):
    w, h = size
    tall = size == TALL
    l, t, r, b = SAFE[size]
    get = lambda k: accent(card.get(k, ""))
    eyebrow = f'<p class="eyebrow">{get("eyebrow")}</p>' if card.get("eyebrow") else ""
    sub = f'<p class="sub">{get("sub")}</p>' if card.get("sub") else ""
    # Text over moving pictures needs the dark tint: a still overlay cannot blur what is behind it.
    css = BASE + f"""
    body{{width:{w}px;height:{h}px}}
    .safe{{position:absolute;left:{l}px;top:{t}px;width:{r - l}px;height:{b - t}px;display:flex;flex-direction:column}}
    .glass{{background:rgb(20 23 18/.78);border:1px solid rgb(255 255 255/.16);box-shadow:0 10px 40px rgb(0 0 0/.28),inset 0 1px 0 rgb(255 255 255/.14)}}
    em{{font-style:normal;color:{COLOURS['sun']}}}
    .eyebrow{{font-size:{30 if tall else 24}px;font-weight:600;letter-spacing:.16em;text-transform:uppercase;color:{COLOURS['sun']}}}
    h1{{font-weight:700;letter-spacing:-.03em;line-height:1.04;text-wrap:balance}}
    .sub{{color:{COLOURS['ink-soft']};line-height:1.35;text-wrap:balance}}
    .pill{{display:inline-flex;align-items:center;gap:16px;border-radius:999px;background:{COLOURS['sun']};color:{COLOURS['accent-ink']};font-weight:600}}
    """
    kind = card["kind"]
    if kind == "title":
        css += f""".safe{{align-items:center;justify-content:center;text-align:center;gap:{30 if tall else 24}px}} h1{{font-size:{96 if tall else 118}px;max-width:{900 if tall else 1500}px}} .sub{{font-size:{42 if tall else 36}px;max-width:{820 if tall else 1100}px}}
        .shade{{position:absolute;inset:0;background:radial-gradient(75% 60% at 50% {45 if tall else 50}%,rgb(14 17 13/.72),rgb(14 17 13/.28) 70%,rgb(14 17 13/.15))}}"""
        body = f'<div class="shade"></div><div class="safe">{eyebrow}<h1>{get("title")}</h1>{sub}</div>'
    elif kind == "chapter":
        css += f""".safe{{justify-content:flex-end;padding-bottom:{0 if tall else 30}px}} .glass{{align-self:flex-start;border-radius:36px;padding:{'44px 46px' if tall else '46px 54px'};max-width:{880 if tall else 860}px;display:flex;flex-direction:column;gap:18px}} h1{{font-size:{76 if tall else 72}px}} .sub{{font-size:{36 if tall else 30}px}}"""
        body = f'<div class="safe"><div class="glass">{eyebrow}<h1>{get("title")}</h1>{sub}</div></div>'
    elif kind == "lower-third":
        css += f""".safe{{justify-content:flex-end;padding-bottom:{0 if tall else 30}px}} .glass{{align-self:flex-start;border-radius:999px;display:flex;align-items:center;gap:{26 if tall else 24}px;padding:{'20px 52px 20px 22px' if tall else '16px 46px 16px 18px'};max-width:100%}}
        .glass svg{{width:{92 if tall else 80}px;height:{92 if tall else 80}px;flex:none}} h1{{font-size:{46 if tall else 38}px;letter-spacing:-.015em;line-height:1.15}} .sub{{font-size:{32 if tall else 25}px;line-height:1.25}}"""
        body = f'<div class="safe"><div class="glass">{inline("mark-color")}<div><h1>{get("title")}</h1>{sub}</div></div></div>'
    elif kind == "caption":
        css += f""".safe{{justify-content:flex-end;align-items:center;padding-bottom:{0 if tall else 20}px}} .glass{{border-radius:{34 if tall else 999}px;padding:{'24px 40px' if tall else '16px 40px'};text-align:center}} h1{{font-size:{52 if tall else 40}px;letter-spacing:-.01em;font-weight:600;line-height:1.2}}"""
        body = f'<div class="safe"><div class="glass"><h1>{get("title")}</h1></div></div>'
    elif kind == "end":
        css += f"""body{{background:radial-gradient(120% 90% at 50% 10%,#2a3a2c 0%,#141712 60%,#0c0e0b 100%)}} .safe{{align-items:center;justify-content:center;text-align:center;gap:{34 if tall else 26}px}}
        .safe>svg{{width:{560 if tall else 400}px}} h1{{font-size:{66 if tall else 56}px}} .sub{{font-size:{36 if tall else 30}px}} .pill{{font-size:{40 if tall else 34}px;padding:{'26px 46px' if tall else '20px 40px'}}} .pill i{{width:18px;height:18px;border-radius:50%;background:#e5484d}}"""
        body = f'<div class="safe">{inline("lockup-stacked-on-dark")}<h1>{get("title")}</h1><span class="pill"><i></i>{get("button")}</span>{sub}</div>'
    else:
        sys.exit(f"Unknown card kind {kind}")
    return f'<!doctype html><meta charset="utf-8"><style>{css}</style>{body}'


def cards():
    for card in json.loads((VIDEO / "cards.json").read_text("utf-8")):
        for name in card.get("formats", ["16x9", "9x16"]):
            yield card, {"16x9": WIDE, "9x16": TALL}[name], VIDEO / f"cards-{name}" / f"{card['name']}.png"


def build_cards():
    shoot([(card_page(card, size), size, out) for card, size, out in cards()])


# ---------------------------------------------------------------- guides

def build_guides():
    sun = (*mark.YELLOW, 255)
    for size, name in ((WIDE, "16x9"), (TALL, "9x16")):
        image = Image.new("RGBA", size, (229, 72, 77, 70))
        pen = ImageDraw.Draw(image)
        l, t, r, b = SAFE[size]
        pen.rectangle((l, t, r, b), fill=(0, 0, 0, 0), outline=sun, width=3)
        w, h = size
        if size == TALL:
            for y in (240, 1680):  # the 3:4 profile grid crop of a cover
                pen.line((0, y, w, y), fill=(111, 179, 217, 255), width=3)
        else:
            for y in (138, 942):  # 2.39:1 bars
                pen.line((0, y, w, y), fill=(111, 179, 217, 255), width=2)
            pen.rectangle((w / 2 - 304, 0, w / 2 + 304, h), outline=(143, 191, 90, 255), width=3)  # what a 9:16 cut keeps
        for k in (1, 2):
            pen.line((w * k / 3, t, w * k / 3, b), fill=(255, 255, 255, 90))
            pen.line((l, h * k / 3, r, h * k / 3), fill=(255, 255, 255, 90))
        (VIDEO / "guides").mkdir(parents=True, exist_ok=True)
        image.save(VIDEO / "guides" / f"safe-area-{name}.png", optimize=True)
        print("   video/guides/safe-area-%s.png" % name)


# ---------------------------------------------------------------- the growing mark

FPS, GROW, HOLD, TURN = 30, 2.1, 1.1, -28


def ease(t):
    return 1 - (1 - min(max(t, 0), 1)) ** 3


def frame(args):
    """The mark at one moment, as Logo.cs grows it, on a clear 1080 square."""
    number, word_path, folder = args
    size, over = 1080, 2
    now = number / FPS
    progress = 1 - (1 - min(now / GROW, 1)) ** 1.6
    full = size * over
    image = Image.new("RGBA", (full, full))
    pen = ImageDraw.Draw(image)
    cx, cy, radius = full / 2, full * 0.42, full * 0.29
    for i in range(mark.LEAVES):
        grown = min(max(progress * mark.LEAVES - i, 0), 1)
        if not grown:
            continue
        length = ease(grown)
        width = length * (.25 + .75 * ease((grown - .15) / .85))
        degrees, colour = leaf(i)
        angle = math.radians(degrees + TURN * (1 - ease(grown)))
        along = (math.sin(angle), -math.cos(angle))
        across = (-along[1], along[0])
        side, reach = radius * mark.WIDTH / 2 / .75 * width, radius * (mark.TIP - mark.FOOT) * length
        at = lambda u, v: tuple(c + along[k] * (radius * mark.FOOT + v * reach) + across[k] * u * side for k, c in enumerate((cx, cy)))
        left = list(mark.curve(at(0, 0), at(-1.1, .22), at(-.9, .72), at(0, 1)))
        right = list(mark.curve(at(0, 1), at(.9, .72), at(1.1, .22), at(0, 0)))
        pen.polygon(left + right, fill=mark.darker(colour))
        pen.polygon(left, fill=colour)
        pen.line([at(0, .1), at(0, .9)], fill=mark.mix(colour, mark.DARK, .4), width=round(radius * .014))
    scale = radius * mark.DROP_SCALE * ease(now / .35)
    if scale:
        grid = list(mark.curve((32, 12), (38, 22), (46, 26), (46, 36)))
        grid += [(32 + 14 * math.cos(math.radians(a)), 36 + 14 * math.sin(math.radians(a))) for a in range(0, 181, 3)]
        grid += list(mark.curve((18, 36), (18, 26), (26, 22), (32, 12)))
        drop = [(cx + (x - 32) * scale, cy + (y - 33) * scale) for x, y in grid]
        rim = scale * 2.5
        for x, y in drop:
            pen.ellipse((x - rim, y - rim, x + rim, y + rim), fill=mark.DARK)
        pen.polygon(drop, fill=mark.YELLOW)
    image = image.resize((size, size), Image.LANCZOS)
    shown = ease((now - GROW + .25) / .6)
    if shown > 0:
        word = Image.open(word_path).convert("RGBA")
        word = word.resize((520, round(520 * word.height / word.width)), Image.LANCZOS)
        word.putalpha(word.getchannel("A").point(lambda a: round(a * shown)))
        image.alpha_composite(word, ((size - 520) // 2, round(size * .77 + 16 * (1 - shown))))
    image.save(Path(folder, f"{number:04d}.png"), compress_level=1)


def ffmpeg(*args):
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", *map(str, args)], check=True)


def build_sting():
    out = VIDEO / "logo-sting"
    out.mkdir(parents=True, exist_ok=True)
    count = round((GROW + HOLD) * FPS)
    with tempfile.TemporaryDirectory() as tmp:
        with ProcessPoolExecutor(min(4, os.cpu_count() or 1)) as pool:
            list(pool.map(frame, [(n, LOGO / "png/wordmark-on-dark.png", tmp) for n in range(count)], chunksize=8))
        frames = ("-framerate", FPS, "-i", Path(tmp, "%04d.png"))
        ffmpeg(*frames, "-c:v", "prores_ks", "-profile:v", "4444", "-pix_fmt", "yuva444p10le", "-alpha_bits", 8, "-qscale:v", 24, "-vendor", "apl0", out / "logo-sting-alpha.mov")
        ffmpeg(*frames, "-c:v", "libvpx-vp9", "-pix_fmt", "yuva420p", "-crf", 24, "-b:v", 0, out / "logo-sting-alpha.webm")
        for (w, h), name in ((WIDE, "16x9"), (TALL, "9x16")):
            ffmpeg("-f", "lavfi", "-i", f"color=c=0x{COLOURS['night'][1:]}:s={w}x{h}:r={FPS}", *frames, "-filter_complex",
                   "[0][1]overlay=(W-w)/2:(H-h)/2:shortest=1,scale=out_color_matrix=bt709,format=yuv420p", "-c:v", "libx264", "-crf", 16, "-preset", "slow",
                   "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-movflags", "+faststart", out / f"logo-sting-{name}.mp4")
    for f in sorted(out.iterdir()):
        print(f"   {f.relative_to(HERE).as_posix()} {f.stat().st_size / 1e6:.1f} MB")


# ---------------------------------------------------------------- previews for brand.md

def fill(path, size):
    im = Image.open(path).convert("RGB")
    s = max(size[0] / im.width, size[1] / im.height)
    im = im.resize((math.ceil(im.width * s), math.ceil(im.height * s)), Image.LANCZOS)
    x, y = (im.width - size[0]) // 2, (im.height - size[1]) // 2
    return im.crop((x, y, x + size[0], y + size[1]))


def sheet(tiles, columns, size, out):
    gap, (w, h) = 16, size
    rows = -(-len(tiles) // columns)
    image = Image.new("RGB", (columns * (w + gap) + gap, rows * (h + gap) + gap), COLOURS["night-deep"])
    for i, tile in enumerate(tiles):
        image.paste(tile.convert("RGB").resize(size, Image.LANCZOS), (gap + i % columns * (w + gap), gap + i // columns * (h + gap)))
    out.parent.mkdir(parents=True, exist_ok=True)
    image.save(out, quality=86)
    print("  ", out.relative_to(HERE).as_posix())


def build_previews():
    for name, size, tile, columns in (("16x9", WIDE, (640, 360), 3), ("9x16", TALL, (306, 544), 6)):
        tiles = []
        for card, s, path in cards():
            if s != size:
                continue
            back = fill(ROOT / card["preview"], size).convert("RGBA") if card.get("preview") else Image.new("RGBA", size, COLOURS["night"])
            back.alpha_composite(Image.open(path))
            tiles.append(back)
        sheet(tiles, columns, tile, HERE / "previews" / f"cards-{name}.jpg")
    tiles = []
    for name in ("lockup-horizontal-on-dark", "lockup-horizontal-on-light", "lockup-horizontal-white", "lockup-stacked-on-dark", "mark-color-disc",
                 "mark-color", "mark-white", "mark-black", "wordmark-on-dark", "wordmark-on-light"):
        back = {"on-light": COLOURS["ink"], "black": COLOURS["sun"], "white": COLOURS["leaf-deep"]}.get(
            next((k for k in ("on-light", "black", "white") if name.endswith(k)), ""), COLOURS["night"])
        tile = Image.new("RGBA", (800, 450), back)
        art = Image.open(LOGO / "png" / f"{name}.png").convert("RGBA")
        art.thumbnail((560, 330), Image.LANCZOS)
        tile.alpha_composite(art, ((800 - art.width) // 2, (450 - art.height) // 2))
        tiles.append(tile)
    sheet(tiles, 5, (400, 225), HERE / "previews" / "logos.jpg")


if __name__ == "__main__":
    chosen = sys.argv[1:] or PARTS
    if bad := set(chosen) - set(PARTS):
        sys.exit(f"Unknown part {', '.join(bad)}; choose from {' '.join(PARTS)}")
    for part in PARTS:
        if part in chosen:
            print(part)
            globals()[f"build_{part}"]()
