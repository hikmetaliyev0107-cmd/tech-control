import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const staticDir = path.resolve(__dirname, '..', 'static');
const distDir = path.resolve(__dirname, '..', 'dist');
const wwwDir = path.resolve(__dirname, 'www');

if (!fs.existsSync(path.join(distDir, 'index.html'))) {
  throw new Error('dist/index.html not found — run trunk build --release inside rust-frontend/ first.');
}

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

// 1. Copy Trunk-compiled Rust/WASM frontend from dist/ into Capacitor www/
for (const entry of fs.readdirSync(distDir)) {
  if (entry === 'index.html' || entry.startsWith('.')) continue;
  copyRecursive(path.join(distDir, entry), path.join(wwwDir, entry));
}

// 2. Copy static styles & crisp vector/PNG icons into www/
for (const name of ['style.css', 'icon-192.png', 'icon-512.png', 'icon.png', 'icons']) {
  const srcPath = path.join(staticDir, name);
  if (fs.existsSync(srcPath)) {
    copyRecursive(srcPath, path.join(wwwDir, name));
  }
}

// 3. Transform dist/index.html so it runs 100% locally inside Capacitor WebView
let html = fs.readFileSync(path.join(distDir, 'index.html'), 'utf-8');
html = html
  .replace(/href="\/static\/manifest\.json"/g, '')
  .replace(/href="\/static\/icon-192\.png"/g, 'href="./icon-192.png"')
  .replace(/src="\/static\/icon-192\.png"/g, 'src="./icon-192.png"')
  .replace(/href="\/static\/style\.css[^"]*"/g, 'href="./style.css"')
  .replace(/href="\/download"/g, 'href="https://tech-control.onrender.com/download"')
  .replace(
    '</head>',
    `  <script>\n    window.TC_API_BASE = 'https://tech-control.onrender.com';\n    window.TC_ASSET_PREFIX = './';\n    window.TC_APK_VERSION = '19.0';\n  </script>\n</head>`
  );

fs.writeFileSync(path.join(wwwDir, 'index.html'), html, 'utf-8');
console.log('Synced Rust WASM dist/ + static assets into Capacitor www/ successfully.');
