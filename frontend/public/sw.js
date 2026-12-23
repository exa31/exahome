const CACHE_NAME = 'exahome-shell-v2.6.3';
const CORE_ASSETS = [
  '/',
  '/manifest.webmanifest',
  '/logo.svg',
  '/favicon.svg',
  '/icons/icon-192.png',
  '/icons/icon-512.png',
];

const STATIC_EXT_RE = /\.(?:js|mjs|css|svg|png|jpg|jpeg|webp|ico|woff2?)$/i;

const OFFLINE_HTML = `<!doctype html>
<html lang="id" style="color-scheme:dark;background:#0b0f17;color:#f1f5f9;font-family:system-ui,-apple-system,sans-serif">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover" />
    <title>ExaHome — Offline</title>
  </head>
  <body style="min-height:100dvh;margin:0;display:flex;align-items:center;justify-content:center;padding:24px;box-sizing:border-box">
    <div style="max-width:360px;width:100%;text-align:center;background:#111827;border:1px solid #1e293b;border-radius:16px;padding:28px 24px">
      <h1 style="font-size:20px;margin:0 0 8px">ExaHome Sedang Offline</h1>
      <p style="font-size:14px;color:#94a3b8;line-height:1.5;margin:0 0 20px">
        Tidak dapat terhubung ke server ExaHome. Pastikan koneksi internet atau tunnel aktif.
      </p>
      <button onclick="location.reload()" style="width:100%;padding:12px 16px;border:0;border-radius:12px;background:linear-gradient(135deg,#06b6d4,#0891b2);color:#04131c;font-weight:700;font-size:14px;cursor:pointer">
        Coba Lagi
      </button>
    </div>
  </body>
</html>`;

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches
      .open(CACHE_NAME)
      .then((cache) => cache.addAll(CORE_ASSETS))
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys
            .filter((key) => key.startsWith('exahome-shell-') && key !== CACHE_NAME)
            .map((key) => caches.delete(key)),
        ),
      )
      .then(() => self.clients.claim()),
  );
});

self.addEventListener('message', (event) => {
  if (event.data?.type === 'SKIP_WAITING') {
    self.skipWaiting();
  }
});

self.addEventListener('fetch', (event) => {
  const req = event.request;
  if (req.method !== 'GET') return;

  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;
  if (url.pathname.startsWith('/api/') || url.pathname === '/api' || url.pathname.startsWith('/docs')) {
    return;
  }

  if (req.mode === 'navigate') {
    event.respondWith(
      fetch(req)
        .then((res) => {
          if (res.ok && res.type === 'basic') {
            const copy = res.clone();
            void caches.open(CACHE_NAME).then((cache) => cache.put('/', copy));
          }
          return res;
        })
        .catch(async () => {
          const cached = await caches.match('/');
          if (cached) return cached;
          return new Response(OFFLINE_HTML, {
            status: 503,
            headers: { 'Content-Type': 'text/html; charset=utf-8' },
          });
        }),
    );
    return;
  }

  const isStaticAsset =
    url.pathname.startsWith('/assets/') ||
    url.pathname.startsWith('/icons/') ||
    STATIC_EXT_RE.test(url.pathname);

  if (!isStaticAsset) return;

  event.respondWith(
    caches.match(req).then((cached) => {
      const fetchAndCache = fetch(req)
        .then((res) => {
          if (res.ok && res.type === 'basic') {
            const copy = res.clone();
            void caches.open(CACHE_NAME).then((cache) => cache.put(req, copy));
          }
          return res;
        })
        .catch(() => cached);

      return cached || fetchAndCache.then((res) => res || Response.error());
    }),
  );
});
