# Branding

The icon set is **FL Studio Mobile**'s launcher icon, taken from the official app's APK
(`res/drawable-xhdpi-v4/ic_launcher.png`, FL Studio Mobile 5.0.6, 192 × 192): the fruit on its dark rounded square.

- `flm.svg`: the same picture wrapped in an SVG (`<image>` of the 256 raster), so the README and the scalable Linux
  icon show it at any size.
- `flm-{16,32,256}.png`: its rasterisations. The web page's icons are the 16 and 32 (`index.html`), the window icon
  the 256 (`src/main.rs`).
- `../linux/icons/hicolor/`: the Linux desktop icons (`<n>x<n>/apps/flm.png` for n = 16, 32, 48, 64, 128, 256 and 512,
  and `scalable/apps/flm.svg`), which `tools/install-desktop-entry.sh` installs.
- `flm-ios-512.png`: the iOS app icon, the icon flattened onto its own dark ground (iOS draws an icon's transparency
  black), which `tools/ios-dist.sh` scales to each icon size.
- `flm-mono.svg` and `flm-mono-{48,64,128,256}.png`: the fruit alone, white on transparency — the in-app logo
  (`AppLogo`, tinted by the draw: `menuFill` on the main screen's logo button, `text` in the main menu header;
  `src/icons/logo.rs`). Not a redrawing: the outline is the alpha channel of the official artwork
  (`flm-fruit.png`), cropped to its bounds and squared, with the alpha cut to two levels so the tint has no grey
  edge; `tools/logo.py` writes it.

`android/app/src/main/res/drawable-nodpi/flm.png` is the Android launcher icon, the 256 raster.

FL Studio Mobile and its icon are Image-Line's; this build only ships them for personal use on the owner's devices.
