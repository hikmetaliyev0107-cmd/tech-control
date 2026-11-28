"""
Customize and sign TechControl.apk to wrap Tech Control cloud URL.
"""

import zipfile
import io
import os
import shutil
from PIL import Image, ImageDraw

BASE_DIR = os.path.dirname(os.path.abspath(__file__))
APK_PATH = os.path.join(BASE_DIR, "TechControl.apk")
TEMP_APK = os.path.join(BASE_DIR, "TechControl_custom.apk")

def create_icon(size):
    img = Image.new('RGBA', (size, size), color=(0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # Rounded orange box
    rad = int(size * 0.22)
    d.rounded_rectangle([(0, 0), (size, size)], radius=rad, fill='#ff6b00')
    # White camera glyph
    w = int(size * 0.5)
    h = int(size * 0.35)
    left = int((size - w) / 2)
    top = int((size - h) / 2) + int(size * 0.05)
    d.rounded_rectangle([(left, top), (left + w, top + h)], radius=int(size * 0.08), fill='#ffffff')
    # Lens circle
    cx, cy = int(size / 2), int(top + h / 2)
    lr = int(h * 0.35)
    d.ellipse([(cx - lr, cy - lr), (cx + lr, cy + lr)], fill='#ff6b00')
    # Flash dot
    d.ellipse([(left + int(w * 0.8), top - int(size * 0.08)), (left + int(w * 0.95), top - int(size * 0.02))], fill='#ffffff')
    
    b = io.BytesIO()
    img.save(b, format='PNG')
    return b.getvalue()

redirect_html = """<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0, maximum-scale=1.0, user-scalable=no, viewport-fit=cover">
<title>Tech Control</title>
<style>
  body { background: #08080c; color: white; margin: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; height: 100vh; font-family: sans-serif; text-align: center; }
  .logo { width: 72px; height: 72px; border-radius: 20px; background: #ff6b00; display: flex; align-items: center; justify-content: center; font-size: 36px; margin-bottom: 16px; box-shadow: 0 10px 25px rgba(255,107,0,0.4); }
  .spinner { width: 32px; height: 32px; border: 3px solid rgba(255,107,0,0.2); border-top-color: #ff6b00; border-radius: 50%; animation: spin 0.8s linear infinite; margin-top: 20px; }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
</head>
<body>
  <div class="logo">📹</div>
  <h2 style="margin:0; font-size:22px; font-weight:900;">TECH CONTROL</h2>
  <div class="spinner"></div>
  <script>
    const targetUrl = "https://warm-afford-jerusalem-containers.trycloudflare.com";
    setTimeout(() => {
      window.location.replace(targetUrl);
    }, 400);
  </script>
</body>
</html>
"""

def customize():
    if not os.path.exists(APK_PATH):
        print("Əsas APK tapılmadı!")
        return

    icon_192 = create_icon(192)
    icon_144 = create_icon(144)
    icon_96 = create_icon(96)
    icon_72 = create_icon(72)
    icon_48 = create_icon(48)

    with zipfile.ZipFile(APK_PATH, 'r') as zin, zipfile.ZipFile(TEMP_APK, 'w', zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            fn = item.filename
            if fn == 'assets/index.html':
                zout.writestr(fn, redirect_html.encode('utf-8'))
            elif fn == 'res/mipmap-xxxhdpi-v4/ic_launcher.png':
                zout.writestr(fn, icon_192)
            elif fn == 'res/mipmap-xxhdpi-v4/ic_launcher.png':
                zout.writestr(fn, icon_144)
            elif fn == 'res/mipmap-xhdpi-v4/ic_launcher.png':
                zout.writestr(fn, icon_96)
            elif fn == 'res/mipmap-hdpi-v4/ic_launcher.png':
                zout.writestr(fn, icon_72)
            elif fn == 'res/mipmap-mdpi-v4/ic_launcher.png':
                zout.writestr(fn, icon_48)
            else:
                zout.writestr(item, zin.read(fn))

    shutil.move(TEMP_APK, APK_PATH)
    print("TechControl.apk uğurla fərdiləşdirildi və hazırlandı! Fayl ölçüsü:", os.path.getsize(APK_PATH))

if __name__ == "__main__":
    customize()
