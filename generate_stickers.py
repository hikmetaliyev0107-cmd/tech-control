"""
QR Code and Printable Stickers Generator for Media Gear Tracker.
Generates an A4 printable sticker sheet HTML file with embedded base64 QR codes.
"""

import json
import os
import base64
import io
import qrcode

def generate_qr_base64(data_text):
    qr = qrcode.QRCode(
        version=1,
        error_correction=qrcode.constants.ERROR_CORRECT_M,
        box_size=8,
        border=1,
    )
    qr.add_data(data_text)
    qr.make(fit=True)
    img = qr.make_image(fill_color="#0f172a", back_color="#ffffff")
    
    buffered = io.BytesIO()
    img.save(buffered, format="PNG")
    return base64.b64encode(buffered.getvalue()).decode("utf-8")

def build_stickers_html(db_path, output_html_path):
    with open(db_path, "r", encoding="utf-8") as f:
        db = json.load(f)
        
    items = db["items"]
    
    html = """<!DOCTYPE html>
<html lang="az">
<head>
<meta charset="UTF-8">
<title>Kamera və Çəkiliş Avadanlıqları — QR Kod Etiketləri</title>
<style>
  @page {
    size: A4;
    margin: 10mm;
  }
  * {
    box-sizing: border-box;
    margin: 0;
    padding: 0;
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
  }
  body {
    background: #f1f5f9;
    color: #0f172a;
    padding: 20px;
  }
  .no-print {
    background: #1e293b;
    color: white;
    padding: 16px 24px;
    border-radius: 12px;
    margin-bottom: 24px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    box-shadow: 0 4px 6px -1px rgba(0,0,0,0.1);
  }
  .no-print button {
    background: #3b82f6;
    color: white;
    border: none;
    padding: 10px 20px;
    border-radius: 8px;
    font-size: 15px;
    font-weight: 600;
    cursor: pointer;
  }
  .no-print button:hover {
    background: #2563eb;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8mm;
  }
  .sticker {
    background: white;
    border: 1.5px dashed #cbd5e1;
    border-radius: 10px;
    padding: 8px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
    text-align: center;
    page-break-inside: avoid;
    height: 52mm;
    position: relative;
    box-shadow: 0 1px 3px rgba(0,0,0,0.05);
  }
  .badge {
    font-size: 9px;
    font-weight: 700;
    text-transform: uppercase;
    padding: 2px 6px;
    border-radius: 4px;
    background: #f8fafc;
    border: 1px solid #e2e8f0;
    color: #475569;
    margin-bottom: 4px;
    width: 100%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .stationary {
    background: #fef2f2;
    border-color: #fecaca;
    color: #b91c1c;
  }
  .title {
    font-size: 11px;
    font-weight: 700;
    color: #0f172a;
    line-height: 1.2;
    max-height: 28px;
    overflow: hidden;
    margin-bottom: 4px;
  }
  .qr-img {
    width: 25mm;
    height: 25mm;
    object-fit: contain;
  }
  .code {
    font-family: monospace;
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.5px;
    color: #1e3a8a;
    background: #eff6ff;
    padding: 2px 6px;
    border-radius: 4px;
    margin-top: 4px;
  }
  @media print {
    body {
      background: white;
      padding: 0;
    }
    .no-print {
      display: none !important;
    }
    .sticker {
      border: 1px solid #94a3b8;
      box-shadow: none;
    }
    .grid {
      gap: 5mm;
    }
  }
</style>
</head>
<body>

<div class="no-print">
  <div>
    <h2 style="margin-bottom: 4px;">Kamera və Çəkiliş Avadanlıqları — QR Kod Etiketləri</h2>
    <p style="font-size: 13px; color: #94a3b8;">Cəmi: 170 ədəd avadanlıq etiketi. Bu səhifəni A4 yapışqanlı kağıza çap edib avadanlıqların üzərinə yapışdıra bilərsiniz.</p>
  </div>
  <button onclick="window.print()">🖨️ Etiketləri Çap Et (Ctrl + P)</button>
</div>

<div class="grid">
"""
    
    for item in items:
        qr_content = f"MEDIA_GEAR:{item['code']}"
        b64_qr = generate_qr_base64(qr_content)
        
        stat_class = "stationary" if item["is_stationary"] else ""
        badge_text = f"📌 {item['home_location'].upper()}" if item["is_stationary"] else item["category"]
        
        html += f"""  <div class="sticker">
    <div class="badge {stat_class}">{badge_text}</div>
    <div class="title">{item['name']} #{item['unit_number']:02d}</div>
    <img class="qr-img" src="data:image/png;base64,{b64_qr}" alt="{item['code']}">
    <div class="code">{item['code']}</div>
  </div>\n"""

    html += """</div>
</body>
</html>
"""

    with open(output_html_path, "w", encoding="utf-8") as f:
        f.write(html)
        
    print(f"Sticker HTML faylı hazırlandı: {output_html_path}")

if __name__ == "__main__":
    db_file = os.path.join(os.path.dirname(__file__), "initial_db.json")
    out_file = os.path.join(os.path.dirname(__file__), "qr_stickers_print.html")
    build_stickers_html(db_file, out_file)
