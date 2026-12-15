"""
Script to patch classes.dex in TechControl.apk and sign it with a valid v1 APK signature.
Ensures shouldOverrideUrlLoading always returns false (0), so WebView loads all URLs
directly inside the native app window without ever launching Chrome or external browsers.
"""

import os
import sys
import zipfile
import struct
import hashlib
import zlib
import base64
import datetime
import io
from PIL import Image, ImageDraw

from cryptography.hazmat.primitives.asymmetric import rsa
from cryptography.hazmat.primitives import hashes, serialization
from cryptography import x509
from cryptography.x509.oid import NameOID
from cryptography.hazmat.primitives.serialization import pkcs7

BASE_DIR = os.path.dirname(os.path.abspath(__file__))
APK_PATH = os.path.join(BASE_DIR, "TechControl.apk")
APK_OUT = os.path.join(BASE_DIR, "TechControl.apk")

def create_icon(size):
    img = Image.new('RGBA', (size, size), color=(0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    rad = int(size * 0.22)
    d.rounded_rectangle([(0, 0), (size, size)], radius=rad, fill='#ff6b00')
    w = int(size * 0.5)
    h = int(size * 0.35)
    left = int((size - w) / 2)
    top = int((size - h) / 2) + int(size * 0.05)
    d.rounded_rectangle([(left, top), (left + w, top + h)], radius=int(size * 0.08), fill='#ffffff')
    cx, cy = int(size / 2), int(top + h / 2)
    lr = int(h * 0.35)
    d.ellipse([(cx - lr, cy - lr), (cx + lr, cy + lr)], fill='#ff6b00')
    d.ellipse([(left + int(w * 0.8), top - int(size * 0.08)), (left + int(w * 0.95), top - int(size * 0.02))], fill='#ffffff')
    
    b = io.BytesIO()
    img.save(b, format='PNG')
    return b.getvalue()

splash_html = """<!DOCTYPE html>
<html lang="az">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0, maximum-scale=1.0, user-scalable=no, viewport-fit=cover">
<title>Tech Control</title>
<style>
  :root { --bg: #f4f6fb; --fg: #0f172a; --muted: #475569; --card: #ffffff; }
  @media (prefers-color-scheme: dark) {
    :root { --bg: #07080d; --fg: #f8fafc; --muted: #a1a7c0; --card: #141724; }
  }
  body { background: var(--bg); color: var(--fg); margin: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; height: 100vh; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; text-align: center; padding: 24px; box-sizing: border-box; }
  .logo { width: 80px; height: 80px; border-radius: 22px; background: linear-gradient(135deg, #f97316, #ea580c); display: flex; align-items: center; justify-content: center; margin-bottom: 16px; box-shadow: 0 12px 30px rgba(249,115,22,0.35); }
  .spinner { width: 34px; height: 34px; border: 3px solid rgba(249,115,22,0.22); border-top-color: #f97316; border-radius: 50%; animation: spin 0.8s linear infinite; margin-top: 22px; }
  @keyframes spin { to { transform: rotate(360deg); } }
  #status { margin-top: 12px; font-size: 13px; color: var(--muted); font-weight: 600; }
  #err { display: none; margin-top: 18px; }
  button { background: #f97316; color: #fff; border: none; padding: 12px 24px; border-radius: 14px; font-weight: 800; font-size: 14px; cursor: pointer; min-height: 48px; }
</style>
</head>
<body>
  <div class="logo">
    <svg width="42" height="42" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round">
      <path d="M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3z"/>
      <circle cx="12" cy="13" r="3.5"/>
    </svg>
  </div>
  <h2 style="margin:0; font-size:24px; font-weight:900; letter-spacing:-0.02em;">TECH CONTROL</h2>
  <p style="margin:5px 0 0; font-size:13px; color:var(--muted);">Peşəkar Avadanlıq İdarəetməsi</p>
  <div class="spinner" id="sp"></div>
  <div id="status">Serverə qoşulur...</div>
  <div id="err">
    <p style="color:#ef4444; font-size:13px; margin-bottom:12px;">Bağlantı gecikir. İnterneti yoxlayıb yenidən cəhd edin.</p>
    <button onclick="go()">🔄 Yenidən Bağlan</button>
  </div>
  <script>
    const targetUrl = "https://tech-control.onrender.com";
    async function go() {
      document.getElementById('sp').style.display = 'block';
      document.getElementById('err').style.display = 'none';
      document.getElementById('status').textContent = 'Serverə qoşulur...';
      const slowHint = setTimeout(() => {
        document.getElementById('status').textContent = 'Server oyadılır, az qaldı (10-30 san)...';
      }, 4500);
      try {
        const ctrl = new AbortController();
        const timer = setTimeout(() => ctrl.abort(), 45000);
        await fetch(targetUrl + '/health', { signal: ctrl.signal, mode: 'no-cors' });
        clearTimeout(timer);
        clearTimeout(slowHint);
        window.location.replace(targetUrl);
      } catch (e) {
        clearTimeout(slowHint);
        // Fallback: try direct navigation unless network totally dead
        if (navigator.onLine) {
          window.location.replace(targetUrl);
        } else {
          document.getElementById('sp').style.display = 'none';
          document.getElementById('status').textContent = '';
          document.getElementById('err').style.display = 'block';
        }
      }
    }
    go();
  </script>
</body>
</html>
"""

def patch_dex(dex_bytes):
    dex = bytearray(dex_bytes)
    
    # Method 1 at 13152: shouldOverrideUrlLoading(WebView, WebResourceRequest) -> return false (0)
    m1_start = 13152 + 16
    m1_patch = bytes([0x12, 0x00, 0x0f, 0x00]) + b'\x00\x00' * 36
    dex[m1_start:m1_start+76] = m1_patch

    # Method 2 at 13244: shouldOverrideUrlLoading(WebView, String) -> return false (0)
    m2_start = 13244 + 16
    m2_patch = bytes([0x12, 0x00, 0x0f, 0x00]) + b'\x00\x00' * 20
    dex[m2_start:m2_start+44] = m2_patch

    # Recompute SHA-1 (bytes 32 to end)
    sha1 = hashlib.sha1(dex[32:]).digest()
    dex[12:32] = sha1

    # Recompute Adler32 (bytes 12 to end)
    adler = zlib.adler32(dex[12:]) & 0xffffffff
    dex[8:12] = struct.pack('<I', adler)
    
    return bytes(dex)

def sign_and_build():
    with zipfile.ZipFile(APK_PATH, 'r') as zin:
        raw_dex = zin.read('classes.dex')
        manifest_xml = zin.read('AndroidManifest.xml')
        resources_arsc = zin.read('resources.arsc')

    patched_dex = patch_dex(raw_dex)

    files_to_pack = {
        'AndroidManifest.xml': manifest_xml,
        'assets/index.html': splash_html.encode('utf-8'),
        'classes.dex': patched_dex,
        'res/mipmap-hdpi-v4/ic_launcher.png': create_icon(72),
        'res/mipmap-mdpi-v4/ic_launcher.png': create_icon(48),
        'res/mipmap-xhdpi-v4/ic_launcher.png': create_icon(96),
        'res/mipmap-xxhdpi-v4/ic_launcher.png': create_icon(144),
        'res/mipmap-xxxhdpi-v4/ic_launcher.png': create_icon(192),
        'resources.arsc': resources_arsc
    }

    # Generate MANIFEST.MF
    manifest_lines = [
        "Manifest-Version: 1.0",
        "Created-By: 1.0 (TechControl)"
    ]
    manifest_entry_digests = {}

    for fn in sorted(files_to_pack.keys()):
        digest = base64.b64encode(hashlib.sha256(files_to_pack[fn]).digest()).decode('ascii')
        entry_lines = [
            f"Name: {fn}",
            f"SHA-256-Digest: {digest}"
        ]
        entry_text = "\r\n".join(entry_lines) + "\r\n\r\n"
        manifest_lines.append("")
        manifest_lines.extend(entry_lines)
        manifest_entry_digests[fn] = base64.b64encode(hashlib.sha256(entry_text.encode('utf-8')).digest()).decode('ascii')

    manifest_content = "\r\n".join(manifest_lines) + "\r\n\r\n"
    manifest_bytes = manifest_content.encode('utf-8')
    manifest_digest = base64.b64encode(hashlib.sha256(manifest_bytes).digest()).decode('ascii')

    # Generate CERT.SF
    sf_lines = [
        "Signature-Version: 1.0",
        "Created-By: 1.0 (TechControl)",
        f"SHA-256-Digest-Manifest: {manifest_digest}"
    ]
    for fn in sorted(files_to_pack.keys()):
        sf_lines.append("")
        sf_lines.append(f"Name: {fn}")
        sf_lines.append(f"SHA-256-Digest: {manifest_entry_digests[fn]}")

    sf_content = "\r\n".join(sf_lines) + "\r\n\r\n"
    sf_bytes = sf_content.encode('utf-8')

    # Generate RSA Key & Certificate
    key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
    subject = issuer = x509.Name([
        x509.NameAttribute(NameOID.COMMON_NAME, u'TechControl'),
        x509.NameAttribute(NameOID.ORGANIZATION_NAME, u'TechControl Studio'),
    ])
    cert = x509.CertificateBuilder().subject_name(
        subject
    ).issuer_name(
        issuer
    ).public_key(
        key.public_key()
    ).serial_number(
        x509.random_serial_number()
    ).not_valid_before(
        datetime.datetime.now(datetime.timezone.utc) - datetime.timedelta(days=1)
    ).not_valid_after(
        datetime.datetime.now(datetime.timezone.utc) + datetime.timedelta(days=10000)
    ).sign(key, hashes.SHA256())

    # Build PKCS#7 CERT.RSA
    builder = pkcs7.PKCS7SignatureBuilder().set_data(sf_bytes)
    builder = builder.add_signer(cert, key, hashes.SHA256())
    rsa_bytes = builder.sign(serialization.Encoding.DER, [pkcs7.PKCS7Options.DetachedSignature])

    # Write output APK
    temp_apk = os.path.join(BASE_DIR, "TechControl_patched.apk")
    with zipfile.ZipFile(temp_apk, 'w', zipfile.ZIP_DEFLATED) as zout:
        # Standard order: META-INF first
        zout.writestr('META-INF/MANIFEST.MF', manifest_bytes)
        zout.writestr('META-INF/CERT.SF', sf_bytes)
        zout.writestr('META-INF/CERT.RSA', rsa_bytes)
        for fn, data in files_to_pack.items():
            zout.writestr(fn, data)

    if os.path.exists(APK_PATH):
        os.remove(APK_PATH)
    os.rename(temp_apk, APK_PATH)
    print(f"✅ TechControl.apk uğurla hazırlandı və imzalandı! Həcm: {os.path.getsize(APK_PATH)} bayt")

if __name__ == '__main__':
    sign_and_build()
