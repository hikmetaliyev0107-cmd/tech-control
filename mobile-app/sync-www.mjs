import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const staticDir = path.resolve(__dirname, '..', 'static');
const wwwDir = path.resolve(__dirname, 'www');

fs.rmSync(wwwDir, { recursive: true, force: true });
fs.mkdirSync(wwwDir, { recursive: true });

const copyRecursive = (src, dest) => {
  const st = fs.statSync(src);
  if (st.isDirectory()) {
    fs.mkdirSync(dest, { recursive: true });
    for (const entry of fs.readdirSync(src)) {
      copyRecursive(path.join(src, entry), path.join(dest, entry));
    }
  } else {
    fs.copyFileSync(src, dest);
  }
};

// Copy static frontend files cleanly into offline www bundle
for (const name of ['style.css', 'app.js', 'icon-192.png', 'icon-512.png', 'icon.png', 'icons']) {
  const srcPath = path.join(staticDir, name);
  if (fs.existsSync(srcPath)) {
    copyRecursive(srcPath, path.join(wwwDir, name));
  }
}

// Transform index.html so it runs 100% locally inside Capacitor WebView (no web link redirect)
let html = fs.readFileSync(path.join(staticDir, 'index.html'), 'utf-8');
html = html
  .replace(/href="\/static\/manifest\.json"/g, '')
  .replace(/href="\/static\/icon-192\.png"/g, 'href="./icon-192.png"')
  .replace(/src="\/static\/icon-192\.png"/g, 'src="./icon-192.png"')
  .replace(/href="\/static\/style\.css[^"]*"/g, 'href="./style.css"')
  .replace(/href="\/download"/g, 'href="https://tech-control.onrender.com/download"')
  .replace(
    /<script src="\/static\/app\.js[^"]*"><\/script>/,
    `<script>\n    window.TC_API_BASE = 'https://tech-control.onrender.com';\n    window.TC_ASSET_PREFIX = './';\n    window.TC_APK_VERSION = '18.1';\n  </script>\n  <script src="./app.js"></script>`
  );

fs.writeFileSync(path.join(wwwDir, 'index.html'), html, 'utf-8');
console.log('Synced static assets into Capacitor www/ successfully.');
