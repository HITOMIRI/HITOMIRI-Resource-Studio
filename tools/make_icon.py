"""Build the app icon from the Studio mark."""
from pathlib import Path
from PIL import Image, ImageDraw

root = Path(__file__).resolve().parents[1]
canvas = Image.new("RGBA", (512, 512))
draw = ImageDraw.Draw(canvas)
draw.rounded_rectangle((18, 18, 494, 494), 92, fill="#122944")
draw.polygon([(95, 137), (181, 137), (150, 220), (250, 220),
              (281, 137), (367, 137), (279, 375), (193, 375),
              (224, 292), (124, 292), (93, 375), (50, 375)], fill="#f3fbff")
draw.polygon([(384, 137), (438, 137), (350, 375), (296, 375)], fill="#25d4ee")
target = root / "src-tauri" / "icons"
target.mkdir(parents=True, exist_ok=True)
canvas.save(target / "icon.ico", sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
canvas.resize((128,128), Image.Resampling.LANCZOS).save(root / "src" / "studio-mark.png")
