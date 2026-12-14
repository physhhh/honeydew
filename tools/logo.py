#!/usr/bin/env python3
"""Writes FL Studio Mobile's icon set.

    python3 tools/logo.py /path/to/ic_launcher.png

`ic_launcher.png` is the official app icon (the press kit's 1024 png, or the APK's
`res/drawable-xhdpi-v4/ic_launcher.png`). The coloured icons come from it; the in-app logo is the line drawing in
`assets/branding/flm-mono.svg`, rasterised white on transparency.
"""

import io
import os
import sys

import cairosvg
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BRAND = os.path.join(ROOT, 'assets', 'branding')


def main(icon_path: str) -> None:
    icon = Image.open(icon_path).convert('RGBA')
    for n in (16, 32, 256):
        icon.resize((n, n), Image.LANCZOS).save(f'{BRAND}/flm-{n}.png')
    ground = Image.new('RGBA', icon.size, (58, 63, 68, 255))
    Image.alpha_composite(ground, icon).resize((512, 512), Image.LANCZOS).save(
        f'{BRAND}/flm-ios-512.png')
    for n in (16, 32, 48, 64, 128, 256, 512):
        icon.resize((n, n), Image.LANCZOS).save(
            f'{ROOT}/assets/linux/icons/hicolor/{n}x{n}/apps/flm.png')
    icon.resize((256, 256), Image.LANCZOS).save(
        f'{ROOT}/android/app/src/main/res/drawable-nodpi/flm.png')

    svg = open(f'{BRAND}/flm-mono.svg', 'rb').read()
    line = Image.open(io.BytesIO(cairosvg.svg2png(bytestring=svg, output_width=1024,
                                                 output_height=1024))).convert('RGBA')
    for n in (48, 64, 128, 256):
        line.resize((n, n), Image.LANCZOS).save(f'{BRAND}/flm-mono-{n}.png')
    print('wrote the icon set')


if __name__ == '__main__':
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
