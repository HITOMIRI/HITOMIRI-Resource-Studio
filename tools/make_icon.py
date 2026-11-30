"""Sync Studio app icons from a HITOMIRI checkout."""
import argparse
from pathlib import Path
from PIL import Image

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("hitomiri_root", type=Path, help="Path to a HITOMIRI checkout")
args = parser.parse_args()

root = Path(__file__).resolve().parents[1]
icon_src = Image.open(
    args.hitomiri_root / "Unity" / "Assets" / "HITOMIRI" / "PlayerIcons" / "HitomiriIcon.png"
).convert("RGBA")
target = root / "src-tauri" / "icons"
target.mkdir(parents=True, exist_ok=True)
icon_src.save(
    target / "icon.ico",
    sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
)
icon_src.resize((256, 256), Image.Resampling.LANCZOS).save(
    root / "src" / "studio-mark.png", optimize=True
)
