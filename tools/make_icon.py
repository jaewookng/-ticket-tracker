"""Draws the app icon: a ticket shape with a check, on a deep teal tile."""
import sys
from PIL import Image, ImageDraw

S = 1024
img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(img)
d.rounded_rectangle([40, 40, S - 40, S - 40], radius=220, fill=(18, 78, 82, 255))
# Ticket body with notches on both sides.
x0, y0, x1, y1 = 190, 300, 834, 724
d.rounded_rectangle([x0, y0, x1, y1], radius=56, fill=(246, 241, 230, 255))
r = 62
cy = (y0 + y1) // 2
d.ellipse([x0 - r, cy - r, x0 + r, cy + r], fill=(18, 78, 82, 255))
d.ellipse([x1 - r, cy - r, x1 + r, cy + r], fill=(18, 78, 82, 255))
# Perforation.
for y in range(y0 + 40, y1 - 20, 46):
    d.rounded_rectangle([636, y, 648, y + 24], radius=6, fill=(18, 78, 82, 110))
# Check mark.
d.line([(318, 520), (410, 610), (560, 420)], fill=(222, 108, 62, 255), width=58, joint="curve")
img.save(sys.argv[1])
