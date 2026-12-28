"""A picture of printed words, for the text recognition tests, and whether this
computer has a recogniser at all (a Linux engine run outside its package needs Tesseract installed)."""
import json
import subprocess

from PIL import Image, ImageDraw, ImageFont

LINES = ("Quarterly report", "Invoice number 2041", "Total due: 350.75", "Thank you for your order")


def words_picture(path, lines=LINES, size=(1240, 900)):
    image = Image.new("RGB", size, "white")
    draw = ImageDraw.Draw(image)
    font = ImageFont.load_default(size=48)
    for i, line in enumerate(lines):
        draw.text((90, 90 + i * 130), line, font=font, fill="black")
    image.save(path, **({"resolution": 150} if str(path).endswith(".pdf") else {}))
    return path


def can_read(engine):
    """The languages the engine says this computer reads; empty when it can't."""
    told = subprocess.run([str(engine), "capabilities"], capture_output=True, text=True, timeout=60, check=True)
    return json.loads(told.stdout)["ocr_languages"]
