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
<html>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0, maximum-scale=1.0, user-scalable=no, viewport-fit=cover">
<title>Tech Control</title>
<style>
  body { background: #08080c; color: white; margin: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; height: 100vh; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; text-align: center; }
  .logo { width: 76px; height: 76px; border-radius: 22px; background: #ff6b00; display: flex; align-items: center; justify-content: center; font-size: 38px; margin-bottom: 16px; box-shadow: 0 10px 30px rgba(255,107,0,0.45); }
  .spinner { width: 34px; height: 34px; border: 3px solid rgba(255,107,0,0.2); border-top-color: #ff6b00; border-radius: 50%; animation: spin 0.8s linear infinite; margin-top: 24px; }
  @keyframes spin { to { transform: rotate(360deg); } }
  #err { display: none; margin-top: 20px; }
  button { background: #ff6b00; color: #fff; border: none; padding: 10px 22px; border-radius: 12px; font-weight: 700; cursor: pointer; }
</style>
</head>
<body>
  <div class="logo">📹</div>
  <h2 style="margin:0; font-size:22px; font-weight:900; letter-spacing:0.5px;">TECH CONTROL</h2>
  <p style="margin:6px 0 0; font-size:13px; color:#8a8d9e;">Peşəkar Avadanlıq İdarəetməsi</p>
  <div class="spinner" id="sp"></div>
  <div id="err">
    <p style="color:#ff5252; font-size:13px; margin-bottom:12px;">Serverlə əlaqə qurulur...</p>
    <button onclick="go()">Yenidən Bağlan</button>
  </div>
  <script>
    const targetUrl = "https://gone-mouth-excluded-minimize.trycloudflare.com";
    function go() {
      window.location.replace(targetUrl);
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
