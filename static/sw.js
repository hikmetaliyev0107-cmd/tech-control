// Tech Control Service Worker v12 — lightweight & safe (never blocks API or fonts)
const CACHE_NAME = 'tech-control-v12';

self.addEventListener('install', (event) => {
  self.skipWaiting();
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys()
      .then((keys) => Promise.all(keys.map((k) => (k !== CACHE_NAME ? caches.delete(k) : null))))
      .then(() => self.clients.claim())
  );
});

self.addEventListener('fetch', (event) => {
  const req = event.request;
  if (req.method !== 'GET') return;
  const url = new URL(req.url);
  // Never intercept cross-origin requests (e.g. Google Fonts) or API calls
  if (url.origin !== self.location.origin || url.pathname.startsWith('/api/')) return;
  if (req.mode === 'navigate') {
    event.respondWith(
      fetch(req).catch(() => new Response('<h2>İnternet bağlantısı yoxdur. Zəhmət olmasa yenidən yoxlayın.</h2>', {
        status: 503,
        headers: { 'Content-Type': 'text/html; charset=utf-8' }
      }))
    );
  }
});
