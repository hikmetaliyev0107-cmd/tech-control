/**
 * TECH CONTROL — Comprehensive Mobile Management System
 * Pure button-based, zero QR, atomic transactions, kits, peer-to-peer handover, roles.
 */

let STATE = {
  studios: [],
  users: [],
  items: [],
  kits: [],
  damages: [],
  history: [],
  stats: {}
};

let CURRENT_USER = null;
let AUTH_TOKEN = null;
let pendingLoginUser = null;
let activeCatalogCat = 'all';
let bulkSelectMode = false;
let selectedBulkCodes = new Set();
let pendingReturnItem = null;
let pendingTransferItem = null;
let transferDefectBlob = null;
let damageReportBlob = null;
let deferredInstallPrompt = null;

const API_BASE = (window.TC_API_BASE || '').replace(/\/$/, '');
const ASSET_PREFIX = window.TC_ASSET_PREFIX || '/static/';

function apiUrl(path) {
  if (!path) return '';
  if (/^https?:\/\//i.test(path)) return path;
  return API_BASE + path;
}

function mediaUrl(path) {
  if (!path) return '';
  if (/^(https?:|data:|blob:)/i.test(path)) return path;
  return path.startsWith('/uploads/') ? (API_BASE + path) : path;
}

// Register Service Worker for web/PWA (skip inside native Capacitor shell)
if ('serviceWorker' in navigator && !window.Capacitor) {
  window.addEventListener('load', () => {
    navigator.serviceWorker.register('/sw.js', { updateViaCache: 'none' }).then(reg => {
      reg.update().catch(() => {});
    }).catch(() => {});
  });
}

window.addEventListener('beforeinstallprompt', (e) => {
  e.preventDefault();
  deferredInstallPrompt = e;
  const btn = document.getElementById('splash-install-btn');
  if (btn) btn.style.display = 'block';
});

async function promptInstallApp() {
  if (deferredInstallPrompt) {
    deferredInstallPrompt.prompt();
    const res = await deferredInstallPrompt.userChoice;
    deferredInstallPrompt = null;
    if (res && res.outcome === 'accepted') {
      const btn = document.getElementById('splash-install-btn');
      if (btn) btn.style.display = 'none';
      showToast("Tech Control telefonunuza tətbiq kimi quraşdırıldı! 🎉", "success");
    }
  } else {
    window.location.href = '/download';
  }
}

const CATEGORY_ICONS = {
  'Kameralar': `<svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m16 13 5.223 3.482a.5.5 0 0 0 .777-.416V7.87a.5.5 0 0 0-.752-.432L16 10.5"/><rect x="2" y="6" width="14" height="12" rx="2.2"/></svg>`,
  'Obyektivlər': `<img src="${ASSET_PREFIX}icons/lens.png?v=5" class="cat-svg-icon" alt="Obyektiv">`,
  'İşıqlar': `<svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 14c.2-1 .7-1.7 1.5-2.5 1-.9 1.5-2.2 1.5-3.5A6 6 0 0 0 6 8c0 1 .2 2.2 1.5 3.5.7.7 1.3 1.5 1.5 2.5"/><path d="M9 18h6"/><path d="M10 22h4"/></svg>`,
  'Ştativ və dayaqlar': `<svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="8.5" y="3" width="7" height="3.5" rx="1" fill="currentColor" fill-opacity="0.14"/><path d="M8.5 4.75H4.5L3 3.5"/><path d="M12 6.5V20"/><path d="M10 6.5 6 21"/><path d="M14 6.5 18 21"/><path d="M8.3 13.5h7.4"/></svg>`,
  'Batareya və adapterlər': `<svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2" y="7" width="16" height="10" rx="2"/><line x1="22" y1="11" x2="22" y2="13"/><line x1="6" y1="10" x2="6" y2="14"/><line x1="10" y1="10" x2="10" y2="14"/></svg>`,
  'Stabilizatorlar': `<img src="${ASSET_PREFIX}icons/stabilizer.png?v=5" class="cat-svg-icon" alt="Stabilizator">`,
  'Simsiz ötürücülər': `<svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4.9 19.1C1 15.2 1 8.8 4.9 4.9"/><path d="M7.8 16.2c-2.3-2.3-2.3-6.1 0-8.5"/><circle cx="12" cy="12" r="2"/><path d="M16.2 7.8c2.3 2.3 2.3 6.1 0 8.5"/><path d="M19.1 4.9C23 8.8 23 15.1 19.1 19"/></svg>`,
  'Softbox və modifikatorlar': `<svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7.5 3.5h9l4.5 4.5v8l-4.5 4.5h-9L3 16V8l4.5-4.5z" fill="currentColor" fill-opacity="0.12"/><circle cx="12" cy="12" r="3.2"/><path d="M12 3.5v5.3M12 15.2v5.3M3 12h5.8M15.2 12H21"/></svg>`,
  'İşıq aksesuarları': `<svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="8" fill="currentColor" fill-opacity="0.12"/><circle cx="12" cy="12" r="4.5"/><circle cx="12" cy="12" r="1.4" fill="currentColor" stroke="none"/><path d="M12 2v2M12 20v2M2 12h2M20 12h2"/></svg>`,
  'Çantalar': `<svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="7" width="18" height="13" rx="2"/><path d="M8 7V5a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/><path d="M3 13h18"/></svg>`,
  'Digər avadanlıqlar': `<svg class="cat-svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20.2 6 3 11l-.9-2.4c-.3-1.1.3-2.2 1.3-2.5l13.5-4c1.1-.3 2.2.3 2.5 1.3Z" fill="currentColor" fill-opacity="0.12"/><path d="m6.2 5.3 3.1 3.9"/><path d="m12.4 3.4 3.1 4"/><path d="M3 11h18v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/></svg>`
};

const CHEER_MESSAGES = [
  '🎉 Uğurlu əməliyyat!',
  '⚡ Sürətli təhvil!',
  '🔥 Əla!',
  '💪 Qeydiyyata alındı!',
  '✨ Tamamlandı!',
  '🎯 Məsuliyyət təsdiqləndi!'
];

// ==================== INITIALIZATION & AUTH HELPERS ====================

function checkNativeApkUpdateBanner() {
  if (!window.Capacitor || !window.TC_APK_VERSION || !STATE?.app_version) return;
  if (STATE.app_version === window.TC_APK_VERSION) return;
  if (document.getElementById('apk-update-banner')) return;
  const header = document.querySelector('.app-header');
  if (!header || !header.parentElement) return;
  const bar = document.createElement('div');
  bar.id = 'apk-update-banner';
  bar.style.cssText = 'display:flex;align-items:center;justify-content:space-between;gap:10px;padding:10px 14px;margin:10px 18px 0;background:var(--orange-bg);border:1px solid var(--orange);border-radius:14px;font-size:12px;font-weight:700;';
  bar.innerHTML = `<span>Yeni tətbiq versiyası (v${escapeHtml(STATE.app_version)}) çıxıb</span><a href="${apiUrl('/api/apk/techcontrol.apk?v=' + encodeURIComponent(STATE.app_version))}" style="padding:6px 12px;border-radius:9px;background:var(--orange);color:#fff;text-decoration:none;font-weight:800;white-space:nowrap;">Yenilə</a>`;
  header.insertAdjacentElement('afterend', bar);
}

function getAuthToken() {
  return AUTH_TOKEN || localStorage.getItem('tc_token') || '';
}

async function apiFetch(url, options = {}) {
  const headers = new Headers(options.headers || {});
  const token = getAuthToken();
  if (token) {
    headers.set('X-Auth-Token', token);
  }
  const res = await fetch(apiUrl(url), { cache: 'no-store', ...options, headers });
  if (res.status === 401 && !url.startsWith('/api/auth/login')) {
    // Session expired or missing
    forceRelogin("Sessiya bitdi — zəhmət olmasa şifrənizlə daxil olun");
  }
  return res;
}

function forceRelogin(msg) {
  localStorage.removeItem('tc_token');
  localStorage.removeItem('tc_user');
  AUTH_TOKEN = null;
  CURRENT_USER = null;
  closeAllSheets();
  document.getElementById('main-app')?.classList.add('hidden');
  showSplash();
  if (msg) showToast(msg, "warn");
}

function compressImageFile(file, maxDim = 1280) {
  return new Promise((resolve) => {
    if (!file || !file.type || !file.type.startsWith('image/')) {
      resolve(file);
      return;
    }
    const reader = new FileReader();
    reader.onload = (ev) => {
      const img = new Image();
      img.onload = () => {
        let w = img.width;
        let h = img.height;
        if (w <= maxDim && h <= maxDim && file.size < 600 * 1024) {
          resolve(file);
          return;
        }
        if (w > h && w > maxDim) {
          h = Math.round(h * maxDim / w);
          w = maxDim;
        } else if (h > maxDim) {
          w = Math.round(w * maxDim / h);
          h = maxDim;
        }
        const canvas = document.createElement('canvas');
        canvas.width = w;
        canvas.height = h;
        const ctx = canvas.getContext('2d');
        ctx.drawImage(img, 0, 0, w, h);
        canvas.toBlob((blob) => {
          resolve(blob || file);
        }, 'image/jpeg', 0.84);
      };
      img.onerror = () => resolve(file);
      img.src = ev.target.result;
    };
    reader.onerror = () => resolve(file);
    reader.readAsDataURL(file);
  });
}

let inFlightStateFetch = null;
let lastStateSignature = '';

function computeStateSignature(st) {
  if (!st) return '';
  const uSig = (st.users || []).map(u => `${u.id}:${u.name}:${u.role}:${u.avatar}:${u.has_password ? 1 : 0}`).join('|');
  const iSig = (st.items || []).map(i => `${i.code}:${i.status}:${i.current_holder_id || ''}:${i.active_kit_id || ''}:${i.condition}`).join('|');
  const kSig = (st.kits || []).map(k => `${k.id}:${(k.items || []).length}:${k.is_available ? 1 : 0}`).join('|');
  const hTop = (st.history && st.history[0]) ? st.history[0].id : '';
  const cMeta = st.chat_meta ? `${st.chat_meta.total}:${st.chat_meta.latest_id}` : '';
  return `${st.stats?.available}:${st.stats?.in_use}:${st.stats?.damaged}:${(st.damages || []).length}:${hTop}:${cMeta}::${kSig}::${uSig}::${iSig}`;
}

async function fetchWithTimeout(url, options = {}, timeoutMs = 9000) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  try {
    return await fetch(apiUrl(url), { cache: 'no-store', ...options, signal: controller.signal });
  } finally {
    clearTimeout(timer);
  }
}

function isStandaloneApp() {
  return Boolean(
    window.Capacitor ||
    window.matchMedia('(display-mode: standalone)').matches ||
    window.navigator.standalone === true ||
    document.referrer.includes('android-app://')
  );
}

document.addEventListener('DOMContentLoaded', async () => {
  // Load saved theme (default Clean Daylight White)
  const savedTheme = localStorage.getItem('tc_theme_v10') || 'light';
  document.body.setAttribute('data-theme', savedTheme);
  const metaTheme = document.querySelector('meta[name="theme-color"]');
  if (metaTheme) metaTheme.setAttribute('content', savedTheme === 'light' ? '#F6F8FC' : '#090B10');

  // Hide redundant install prompts when already running as an installed iOS/Android app
  if (isStandaloneApp()) {
    document.getElementById('hdr-install-link')?.classList.add('hidden');
    document.getElementById('splash-install-wrap')?.classList.add('hidden');
    document.getElementById('more-install-btn')?.classList.add('hidden');
  }

  // Load saved session token & user
  AUTH_TOKEN = localStorage.getItem('tc_token');
  const savedUser = localStorage.getItem('tc_user');
  if (savedUser && AUTH_TOKEN) {
    try {
      const parsed = JSON.parse(savedUser);
      CURRENT_USER = (parsed && parsed.id) ? parsed : null;
    } catch(e) {
      CURRENT_USER = null;
    }
  }
  if (!CURRENT_USER || !AUTH_TOKEN) {
    localStorage.removeItem('tc_user');
    localStorage.removeItem('tc_token');
    CURRENT_USER = null;
    AUTH_TOKEN = null;
  }

  // Show splash immediately with cached users while server syncs if not logged in
  if (!CURRENT_USER || !AUTH_TOKEN) {
    showSplash();
  } else {
    const splashContainer = document.getElementById('splash-users-container');
    if (splashContainer) {
      splashContainer.innerHTML = `<div style="grid-column: 1 / -1; text-align: center; padding: 24px; color: var(--text-muted); font-size: 13px;">🔄 Sessiya yoxlanılır...</div>`;
    }
  }

  if (CURRENT_USER && AUTH_TOKEN) {
    // Load state and verify session token in parallel so cold-start doesn't wait twice
    let meRes = null;
    try {
      const results = await Promise.allSettled([
        fetchAppState(),
        fetchWithTimeout('/api/auth/me', { headers: { 'X-Auth-Token': AUTH_TOKEN } }, 20000)
      ]);
      if (results[1].status === 'fulfilled') {
        meRes = results[1].value;
      }
    } catch (e) {
      meRes = null;
    }

    if (meRes && meRes.ok) {
      try {
        const meData = await meRes.json();
        CURRENT_USER = meData.user;
        localStorage.setItem('tc_user', JSON.stringify(CURRENT_USER));
      } catch (e) {}
      enterMainApp();
    } else if (meRes && (meRes.status === 401 || meRes.status === 403 || meRes.status === 404)) {
      forceRelogin();
    } else {
      // Slow Render wake-up / offline fallback: enter app & keep syncing + verify session
      enterMainApp();
      const wakeTimer = setInterval(async () => {
        await fetchAppState();
        if (STATE.users && STATE.users.length) {
          clearInterval(wakeTimer);
          try {
            const checkRes = await fetchWithTimeout('/api/auth/me', { headers: { 'X-Auth-Token': AUTH_TOKEN } }, 10000);
            if (!checkRes.ok) {
              forceRelogin("Sessiya bitdi — zəhmət olmasa şifrənizlə daxil olun");
              return;
            }
          } catch (e) {}
          renderAllViews();
        }
      }, 2500);
    }
  } else {
    // Load backend state (20s timeout handles Render cold-start smoothly)
    await fetchAppState();
    renderSplashUsersList();
    // If initial fetch failed (e.g. deploy restart), retry fast every 2.5s until loaded
    if (!STATE.users || !STATE.users.length) {
      const retryTimer = setInterval(async () => {
        await fetchAppState();
        if (STATE.users && STATE.users.length) {
          clearInterval(retryTimer);
          if (!CURRENT_USER && !pendingLoginUser) renderSplashUsersList();
        }
      }, 2500);
    }
  }

  // Auto-sync every 7 seconds — only re-render DOM when data actually changed!
  setInterval(async () => {
    const changed = await fetchAppState();
    if (changed) {
      if (CURRENT_USER) {
        renderAllViews();
      } else if (document.getElementById('splash')?.style.display !== 'none' && !pendingLoginUser) {
        renderSplashUsersList();
      }
    }
  }, 7000);

  // Fast 3s refresh only while user actively views the Chat tab
  setInterval(() => {
    if (CURRENT_USER && document.getElementById('tab-chat')?.classList.contains('active')) {
      loadChatMessages(false);
    }
  }, 3000);
});

async function fetchAppState() {
  if (inFlightStateFetch) return inFlightStateFetch;
  inFlightStateFetch = (async () => {
    try {
      const token = getAuthToken();
      const headers = token ? { 'X-Auth-Token': token } : {};
      const res = await fetchWithTimeout('/api/state?t=' + Date.now(), { headers }, 20000);
      if (res.ok) {
        const nextState = await res.json();
        const nextSig = computeStateSignature(nextState);
        const changed = nextSig !== lastStateSignature;
        STATE = nextState;
        lastStateSignature = nextSig;
        if (STATE.users && STATE.users.length) {
          try {
            localStorage.setItem('tc_cached_users', JSON.stringify(STATE.users));
          } catch (e) {}
        }
        if (CURRENT_USER && STATE.users && STATE.users.length) {
          const freshMe = STATE.users.find(u => u.id === CURRENT_USER.id);
          if (freshMe) {
            CURRENT_USER = freshMe;
            localStorage.setItem('tc_user', JSON.stringify(CURRENT_USER));
          }
        }
        checkNativeApkUpdateBanner();
        return changed;
      }
    } catch(err) {
      console.warn("Server offline/slow:", err);
    } finally {
      inFlightStateFetch = null;
    }
    return false;
  })();
  return inFlightStateFetch;
}

// ==================== USER LOGIN & SPLASH ====================

function renderUserAvatar(avatar, size = 28) {
  const av = avatar || '👤';
  if (typeof av === 'string' && (av.startsWith('/') || av.startsWith('http') || av.startsWith('data:'))) {
    return `<img src="${mediaUrl(av)}" class="u-avatar-img" alt="avatar" style="width:${size}px; height:${size}px; border-radius:50%; object-fit:cover; display:inline-block; vertical-align:middle;">`;
  }
  return av;
}

function getRoleBadgeClass(role) {
  const r = (role || 'operator')
    .replace(/İ/g, 'i')
    .replace(/I/g, 'i')
    .toLowerCase()
    .replace(/ə/g, 'e')
    .replace(/ı/g, 'i')
    .replace(/ş/g, 's')
    .replace(/ç/g, 'c')
    .replace(/ğ/g, 'g')
    .replace(/ö/g, 'o')
    .replace(/ü/g, 'u')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/\s+/g, '-');
  return `role-${r}`;
}

function renderSplashUsersList() {
  const container = document.getElementById('splash-users-container');
  if (!container) return;

  let users = (STATE.users && STATE.users.length) ? STATE.users : null;
  if (!users) {
    try {
      const cached = localStorage.getItem('tc_cached_users');
      if (cached) users = JSON.parse(cached);
    } catch (e) {}
  }

  if (users && users.length) {
    container.innerHTML = users.map(u => {
      const lockBadge = u.has_password
        ? '<span class="splash-lock-tag" title="Şifrəli hesab">🔒</span>'
        : '<span class="splash-lock-tag" title="İlk dəfə şifrə qoyulmalıdır">🆕</span>';
      return `
        <div class="user-select-row" onclick="loginUser('${u.id}')">
          ${lockBadge}
          <div class="u-avatar-badge">${renderUserAvatar(u.avatar, 42)}</div>
          <div class="u-crew-name">${u.name}</div>
          <span class="u-role-pill ${getRoleBadgeClass(u.role)}">${u.role || 'OPERATOR'}</span>
        </div>
      `;
    }).join('');
  } else {
    container.innerHTML = `
      <div style="grid-column: 1 / -1; text-align: center; padding: 20px; color: var(--text-muted); font-size: 13px;">
        <div style="margin-bottom: 10px;">⏳ Serverlə əlaqə qurulur...</div>
        <button type="button" class="btn-upload-avatar" onclick="manualRetrySplash()">🔄 Yenidən Yüklə</button>
      </div>
    `;
  }
}

async function manualRetrySplash() {
  showToast("Server yoxlanılır...", "success");
  await fetchAppState();
  renderSplashUsersList();
}

function showSplash() {
  const splash = document.getElementById('splash');
  splash.style.display = 'flex';
  splash.classList.remove('out');
  backToUserSelect();
  renderSplashUsersList();
}

function loginUser(userId) {
  let user = STATE.users && STATE.users.find(u => u.id === userId);
  if (!user) {
    try {
      const cached = JSON.parse(localStorage.getItem('tc_cached_users') || '[]');
      user = cached.find(u => u.id === userId);
    } catch (e) {}
  }
  if (!user) {
    showToast("İstifadəçi məlumatları yüklənir, gözləyin...", "warn");
    return;
  }
  pendingLoginUser = user;

  document.getElementById('splash-select-step').classList.add('hidden');
  document.getElementById('splash-auth-box').classList.remove('hidden');

  document.getElementById('auth-user-ava').innerHTML = renderUserAvatar(user.avatar, 40);
  document.getElementById('auth-user-name').textContent = user.name;
  const roleEl = document.getElementById('auth-user-role');
  roleEl.textContent = user.role || 'OPERATOR';
  roleEl.className = 'u-role-pill ' + getRoleBadgeClass(user.role);

  const pwInput = document.getElementById('auth-password-input');
  const confirmWrap = document.getElementById('auth-confirm-wrap');
  const confirmInput = document.getElementById('auth-password-confirm');
  const promptDesc = document.getElementById('auth-prompt-desc');
  const submitBtn = document.getElementById('auth-submit-btn');

  pwInput.value = '';
  pwInput.type = 'password';
  confirmInput.value = '';

  if (user.has_password) {
    confirmWrap.classList.add('hidden');
    promptDesc.textContent = '🔒 Hesabınıza daxil olmaq üçün şifrənizi yazın:';
    submitBtn.textContent = '🔓 Daxil Ol';
  } else {
    confirmWrap.classList.remove('hidden');
    promptDesc.textContent = '🛡️ İlk girişdir: özünüz üçün şifrə təyin edin ki, heç kim sizin adınızdan texnika götürə bilməsin:';
    submitBtn.textContent = '✅ Şifrəni Qoy və Daxil Ol';
  }

  setTimeout(() => pwInput.focus(), 80);
}

function backToUserSelect() {
  pendingLoginUser = null;
  document.getElementById('splash-auth-box')?.classList.add('hidden');
  document.getElementById('splash-select-step')?.classList.remove('hidden');
}

function togglePasswordVisibility(inputId) {
  const inp = document.getElementById(inputId);
  if (!inp) return;
  inp.type = inp.type === 'password' ? 'text' : 'password';
}

async function submitSplashAuth() {
  if (!pendingLoginUser) return;
  const pw = document.getElementById('auth-password-input').value.trim();
  const confirmPw = document.getElementById('auth-password-confirm').value.trim();

  if (pw.length < 4) {
    showToast("Şifrə ən azı 4 simvol olmalıdır!", "warn");
    return;
  }

  if (!pendingLoginUser.has_password && pw !== confirmPw) {
    showToast("Şifrələr uyğun gəlmir, yenidən yoxlayın!", "error");
    return;
  }

  try {
    const res = await fetch(apiUrl('/api/auth/login'), {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ user_id: pendingLoginUser.id, password: pw })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Giriş alınmadı');

    AUTH_TOKEN = data.token;
    CURRENT_USER = data.user;
    localStorage.setItem('tc_token', AUTH_TOKEN);
    localStorage.setItem('tc_user', JSON.stringify(CURRENT_USER));

    if (data.first_setup) {
      showToast("Şifrəniz qorunma altına alındı! 🔒", "success");
    }

    await fetchAppState();
    vibrate([40]);
    const splash = document.getElementById('splash');
    splash.classList.add('out');
    setTimeout(() => {
      splash.style.display = 'none';
      pendingLoginUser = null;
      enterMainApp();
    }, 320);
  } catch (err) {
    vibrate([80, 40, 80]);
    showToast(err.message, "error");
  }
}

function enterMainApp() {
  const splash = document.getElementById('splash');
  if (splash) {
    splash.classList.add('out');
    splash.style.display = 'none';
  }
  document.getElementById('main-app')?.classList.remove('hidden');
  updateUserHeader();
  renderAllViews();

  const urlTab = new URLSearchParams(window.location.search).get('tab');
  if (urlTab && ['catalog', 'people', 'kits', 'studios', 'damages', 'chat'].includes(urlTab)) {
    if (urlTab === 'chat') openChatTab();
    else switchNavTab(urlTab, false);
  }
}

function updateUserHeader() {
  if (!CURRENT_USER) return;
  document.getElementById('hdr-avatar').innerHTML = renderUserAvatar(CURRENT_USER.avatar, 32);
  document.getElementById('hdr-name').textContent = CURRENT_USER.name;
  const roleBadge = document.getElementById('hdr-role-badge');
  roleBadge.textContent = CURRENT_USER.role || 'OPERATOR';
  roleBadge.className = 'u-role-pill ' + getRoleBadgeClass(CURRENT_USER.role);

  const isAdmin = CURRENT_USER.role === 'ADMIN';
  // Toggle admin visibility cleanly via .hidden so responsive CSS classes remain intact
  const adminNav = document.getElementById('nav-btn-admin');
  if (adminNav) {
    adminNav.classList.toggle('hidden', !isAdmin);
  }
  const moreAdminBtn = document.getElementById('more-admin-btn');
  if (moreAdminBtn) {
    moreAdminBtn.classList.toggle('hidden', !isAdmin);
  }
  const addKitBtn = document.getElementById('btn-admin-add-kit');
  if (addKitBtn) {
    addKitBtn.style.display = isAdmin ? 'block' : 'none';
  }
}

function openMobileMoreSheet() {
  const dmgCount = (STATE.damages || []).filter(d => !d.resolved).length;
  const badge = document.getElementById('more-dmg-badge');
  if (badge) {
    badge.textContent = dmgCount;
    badge.classList.toggle('hidden', dmgCount === 0);
  }
  openSheet('sheet-mobile-more');
}

// ==================== RENDER ALL CORE VIEWS ====================

function renderAllViews() {
  updateUserHeader();
  renderStatsStrip();
  renderMyGearShelf();
  renderCatalog();
  renderPeopleView();
  renderKitsView();
  renderStudiosView();
  renderDamagesView();
  renderHistoryView();
  populateDropdowns();
  updateChatBadges();
  if (document.getElementById('tab-chat')?.classList.contains('active')) {
    renderChatChannelsBar();
    loadChatMessages(false);
  }
}

function renderStatsStrip() {
  if (!STATE.stats) return;
  document.getElementById('stat-avail').textContent = STATE.stats.available || 0;
  document.getElementById('stat-inuse').textContent = STATE.stats.in_use || 0;
  document.getElementById('stat-dmg').textContent = STATE.stats.damaged || 0;
}

// ==================== 1. MƏNDƏ OLANLAR (TOP SHELF) ====================

function renderMyGearShelf() {
  const shelf = document.getElementById('my-gear-shelf');
  const list = document.getElementById('my-gear-list');
  const countBadge = document.getElementById('my-gear-badge');
  const hdrCount = document.getElementById('hdr-holding-count');

  if (!CURRENT_USER) return;

  const myItems = (STATE.items || []).filter(i => i.current_holder_id === CURRENT_USER.id);
  hdrCount.textContent = `${myItems.length} əldə`;
  countBadge.textContent = myItems.length;

  const bulkRetBtn = document.getElementById('btn-bulk-return-shelf');
  if (bulkRetBtn) {
    if (myItems.length >= 2) {
      bulkRetBtn.style.display = 'inline-flex';
      bulkRetBtn.textContent = `↩️ Hamısını Qaytar (${myItems.length})`;
    } else {
      bulkRetBtn.style.display = 'none';
    }
  }

  // Group active held kits for 1-tap Kit Return
  const kitStrip = document.getElementById('my-kits-return-strip');
  if (kitStrip) {
    const kitGroups = {};
    myItems.forEach(it => {
      if (it.active_kit_id) {
        if (!kitGroups[it.active_kit_id]) {
          kitGroups[it.active_kit_id] = { id: it.active_kit_id, name: it.active_kit_name || 'Dəst', count: 0 };
        }
        kitGroups[it.active_kit_id].count++;
      }
    });
    const kitEntries = Object.values(kitGroups);
    if (kitEntries.length > 0) {
      kitStrip.style.display = 'flex';
      kitStrip.innerHTML = kitEntries.map(k => `
        <button type="button" class="kit-return-pill" onclick="openKitReturnSheet('${k.id}')">
          🎒 Dəsti Qaytar: ${escapeHtml(k.name)} (${k.count} ədəd)
        </button>
      `).join('');
    } else {
      kitStrip.style.display = 'none';
      kitStrip.innerHTML = '';
    }
  }

  if (myItems.length === 0) {
    shelf.classList.add('hidden');
    return;
  }

  shelf.classList.remove('hidden');
  list.innerHTML = myItems.map(item => {
    const icon = CATEGORY_ICONS[item.category] || '📦';
    const dateFormatted = item.last_action_date 
      ? new Date(item.last_action_date).toLocaleTimeString('az-AZ', { hour: '2-digit', minute: '2-digit' }) 
      : 'Yeni';

    return `
      <div class="my-gear-card">
        <div class="mg-top">
          <div class="mg-icon">${icon}</div>
          <button class="mg-return-btn" onclick="openReturnConfirmSheet('${item.code}')">
            ↩ Qaytar
          </button>
        </div>
        <div class="mg-name" title="${item.name}">${item.name} #${String(item.unit_number).padStart(2, '0')}</div>
        <div>
          <span class="mg-code">${item.code}</span>
        </div>
        <div class="mg-date">Saat: ${dateFormatted}</div>
      </div>
    `;
  }).join('');
}

function openReturnConfirmSheet(itemCode) {
  const item = (STATE.items || []).find(i => i.code === itemCode);
  if (!item) return;

  pendingReturnItem = item;
  document.getElementById('return-modal-text').innerHTML = `
    <strong>${item.name} #${item.unit_number}</strong> (${item.code}) avadanlığını təhvil vermək istəyirsiniz?
  `;

  // Populate studio selector
  const picker = document.getElementById('return-studio-picker');
  picker.innerHTML = (STATE.studios || []).map(s => `
    <option value="${s.id}" ${s.id === item.home_location ? 'selected' : ''}>
      ${s.name} ${s.id === item.home_location ? '(Əsas Məkanı)' : ''}
    </option>
  `).join('');

  document.getElementById('btn-confirm-return').onclick = executeReturnAction;
  openSheet('sheet-return');
}

async function executeReturnAction() {
  if (!pendingReturnItem || !CURRENT_USER) return;
  const studioId = document.getElementById('return-studio-picker').value || 's1';

  vibrate([50]);
  closeAllSheets();

  try {
    const res = await apiFetch('/api/action/return', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        item_code: pendingReturnItem.code,
        user_id: CURRENT_USER.id,
        studio_id: studioId
      })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Xəta baş verdi');

    triggerConfetti();
    showToast(data.message, 'success');
    await fetchAppState();
    renderAllViews();
  } catch(err) {
    showToast(err.message, 'error');
  }
}

// ==================== 2. ANBAR / KATALOG (GROUPED + PREFIX SEARCH + 1-TOXUNUŞ) ====================

const expandedModelGroups = new Set();

function normalizeSearchText(str) {
  return String(str || '')
    .replace(/İ/g, 'i')
    .replace(/I/g, 'i')
    .toLowerCase()
    .replace(/ə/g, 'e')
    .replace(/ı/g, 'i')
    .replace(/ş/g, 's')
    .replace(/ç/g, 'c')
    .replace(/ğ/g, 'g')
    .replace(/ö/g, 'o')
    .replace(/ü/g, 'u')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .trim();
}

function scorePrefixMatch(item, rawQuery) {
  const nq = normalizeSearchText(rawQuery);
  if (!nq) return 1;
  const nn = normalizeSearchText(item.name);
  const nc = normalizeSearchText(item.code);
  const words = nn.split(/[\s\-_\/]+/).filter(Boolean);
  const codeSegs = nc.split(/[\-_]+/).filter(Boolean);

  if (nn.startsWith(nq)) return 4;
  if (words.some(w => w.startsWith(nq))) return 3;
  if (nc.startsWith(nq) || codeSegs.some(c => c.startsWith(nq))) return 2;
  if (nq.length >= 4 && (nn.includes(nq) || nc.includes(nq))) return 1;
  return 0;
}

function toggleModelDropdown(groupKey) {
  if (expandedModelGroups.has(groupKey)) expandedModelGroups.delete(groupKey);
  else expandedModelGroups.add(groupKey);
  renderCatalog();
}

function toggleGroupBulkCodes(codes) {
  if (!Array.isArray(codes) || codes.length === 0) return;
  const allSelected = codes.every(c => selectedBulkCodes.has(c));
  codes.forEach(c => {
    if (allSelected) selectedBulkCodes.delete(c);
    else selectedBulkCodes.add(c);
  });
  vibrate([15]);
  renderCatalog();
}

function renderCatalog() {
  const container = document.getElementById('catalog-gear-container');
  const chipsContainer = document.getElementById('catalog-chips-container');
  const search = (document.getElementById('catalog-search-input')?.value || '').trim();

  // Category chips
  const categories = Object.keys(CATEGORY_ICONS);
  chipsContainer.innerHTML = `
    <div class="filter-chip ${activeCatalogCat === 'all' ? 'active' : ''}" onclick="setCatalogCategory('all')">
      Hamısı (${STATE.items.length})
    </div>
  ` + categories.map(cat => {
    const count = (STATE.items || []).filter(i => i.category === cat).length;
    return `
      <div class="filter-chip ${activeCatalogCat === cat ? 'active' : ''}" onclick="setCatalogCategory('${cat}')">
        ${CATEGORY_ICONS[cat]} ${cat} (${count})
      </div>
    `;
  }).join('');

  // Prefix-prioritized filter
  let filtered = (STATE.items || [])
    .filter(item => activeCatalogCat === 'all' || item.category === activeCatalogCat)
    .map(item => ({ item, score: scorePrefixMatch(item, search) }))
    .filter(entry => entry.score > 0);

  if (search) {
    filtered.sort((a, b) => b.score - a.score || a.item.name.localeCompare(b.item.name));
  }
  const filteredItems = filtered.map(e => e.item);

  if (filteredItems.length === 0) {
    container.innerHTML = `<div style="text-align:center; padding:30px; color:var(--text-muted); font-size:13px;">Uyğun avadanlıq tapılmadı</div>`;
    return;
  }

  // Group identical models into a single card with a dropdown list for individual units
  const groupOrder = [];
  const groupsMap = {};
  filteredItems.forEach(item => {
    const gk = `${item.category}::${item.name}`;
    if (!groupsMap[gk]) {
      groupsMap[gk] = { key: gk, name: item.name, category: item.category, units: [] };
      groupOrder.push(groupsMap[gk]);
    }
    groupsMap[gk].units.push(item);
  });

  container.innerHTML = groupOrder.map(grp => {
    const units = grp.units;
    const icon = CATEGORY_ICONS[grp.category] || '📦';

    // Single-unit model: matches exact same sleek horizontal card layout as grouped cards
    if (units.length === 1) {
      const item = units[0];
      const isAvail = item.status === 'available';
      const isMine = item.current_holder_id === CURRENT_USER?.id;
      const holder = item.current_holder_id ? STATE.users.find(u => u.id === item.current_holder_id) : null;
      const holderName = holder ? holder.name : 'Naməlum';
      const isChecked = bulkSelectMode && isAvail && selectedBulkCodes.has(item.code);

      let topBadge = isMine
        ? `<span class="tag-badge tag-avail"><span class="status-dot teal"></span>Məndə</span>`
        : isAvail
        ? `<span class="tag-badge tag-avail"><span class="status-dot green"></span>Hazır</span>`
        : `<span class="tag-badge tag-inuse"><span class="status-dot amber"></span>${escapeHtml(holderName.split(' ')[0])}</span>`;
      if (bulkSelectMode && isAvail) {
        topBadge = `<span class="tag-badge ${isChecked ? 'tag-avail' : ''}" style="font-size:11px;">${isChecked ? 'Seçildi' : 'Seç'}</span>`;
      }

      let extraTags = '';
      if (item.is_stationary) extraTags += `<span class="tag-badge tag-stat">Daimi</span>`;
      if (item.condition === 'broken') extraTags += `<span class="tag-badge tag-dmg">Sınıq</span>`;
      else if (item.condition === 'minor_defect') extraTags += `<span class="tag-badge tag-dmg">Qüsur</span>`;

      let actionBtn = '';
      if (bulkSelectMode && isAvail) {
        actionBtn = `<button type="button" class="btn-grab-touch" style="padding:7px 13px; font-size:11.5px; ${isChecked ? 'background:var(--green);' : 'background:var(--bg-slot); color:var(--text-primary); box-shadow:none;'}" onclick="event.stopPropagation(); toggleBulkCode('${item.code}')">${isChecked ? 'Seçildi' : '+ Seç'}</button>`;
      } else if (isMine) {
        actionBtn = `<button type="button" class="mg-return-btn" style="padding:7px 13px; font-size:11.5px;" onclick="event.stopPropagation(); openReturnConfirmSheet('${item.code}')">Qaytar</button>`;
      } else if (isAvail) {
        actionBtn = `<button type="button" class="btn-grab-touch" style="padding:7px 14px; font-size:11.5px;" onclick="event.stopPropagation(); executeOneTouchGrab('${item.code}')">Götür</button>`;
      } else {
        actionBtn = `<button type="button" class="btn-transfer-touch" style="padding:7px 13px; font-size:11.5px;" onclick="event.stopPropagation(); openTransferSheet('${item.code}')">Təhvil al</button>`;
      }

      const statusClass = (item.condition === 'broken') ? 'is-broken' : isMine ? 'is-mine' : isAvail ? 'is-avail' : 'is-inuse';
      const tileClick = (bulkSelectMode && isAvail) ? `toggleBulkCode('${item.code}')` : `openGearDetails('${item.code}')`;

      return `
        <div class="gear-row gear-tile gear-group-card ${statusClass} ${isChecked ? 'bulk-selected' : ''}" onclick="${tileClick}">
          <div style="display:flex; align-items:center; justify-content:space-between; gap:10px; flex-wrap:wrap; width:100%;">
            <div style="display:flex; align-items:center; gap:10px; min-width:0; flex:1;">
              <div class="gr-icon">${icon}</div>
              <div style="min-width:0;">
                <div class="gr-title" title="${escapeHtml(item.name)}">${escapeHtml(item.name)} #${String(item.unit_number).padStart(2, '0')}</div>
                <div class="gr-meta" style="margin-top:3px;">
                  ${topBadge}
                  <span class="gr-code-pill">${escapeHtml(item.code)}</span>
                  ${extraTags}
                </div>
              </div>
            </div>
            <div class="gear-group-header-actions">
              ${actionBtn}
            </div>
          </div>
        </div>
      `;
    }

    // Multi-unit model (e.g. FX3 batareya x11): ONE grouped card + compact dropdown menu
    const availUnits = units.filter(u => u.status === 'available');
    const mineUnits = units.filter(u => u.current_holder_id === CURRENT_USER?.id);
    const inUseUnits = units.filter(u => u.status !== 'available' && u.current_holder_id !== CURRENT_USER?.id);
    const isExpanded = expandedModelGroups.has(grp.key);
    const safeKeyAttr = grp.key.replace(/'/g, "\\'");

    const availCodes = availUnits.map(u => u.code);
    const allGroupChecked = bulkSelectMode && availCodes.length > 0 && availCodes.every(c => selectedBulkCodes.has(c));

    let primaryBtn = '';
    if (bulkSelectMode && availCodes.length > 0) {
      primaryBtn = `<button type="button" class="btn-grab-touch" style="padding:7px 12px; font-size:11.5px; ${allGroupChecked ? 'background:var(--green);' : ''}" onclick='event.stopPropagation(); toggleGroupBulkCodes(${JSON.stringify(availCodes)})'>${allGroupChecked ? 'Hamısı seçilib' : `+ Seç (${availCodes.length})`}</button>`;
    } else if (availUnits.length > 0) {
      primaryBtn = `<button type="button" class="btn-grab-touch" style="padding:7px 13px; font-size:11.5px;" onclick="event.stopPropagation(); executeOneTouchGrab('${availUnits[0].code}')">1 ədəd götür</button>`;
    } else if (mineUnits.length > 0) {
      primaryBtn = `<button type="button" class="mg-return-btn" style="padding:7px 12px; font-size:11.5px;" onclick="event.stopPropagation(); openReturnConfirmSheet('${mineUnits[0].code}')">Qaytar</button>`;
    } else if (inUseUnits.length > 0) {
      primaryBtn = `<button type="button" class="btn-transfer-touch" style="padding:7px 12px; font-size:11.5px;" onclick="event.stopPropagation(); openTransferSheet('${inUseUnits[0].code}')">Təhvil al</button>`;
    }

    const unitsHtml = isExpanded ? `
      <div class="gear-group-units" onclick="event.stopPropagation()">
        ${units.map(u => {
          const uAvail = u.status === 'available';
          const uMine = u.current_holder_id === CURRENT_USER?.id;
          const uHolder = u.current_holder_id ? STATE.users.find(x => x.id === u.current_holder_id) : null;
          const uChecked = bulkSelectMode && uAvail && selectedBulkCodes.has(u.code);
          const uBadge = uMine
            ? `<span class="tag-badge tag-avail"><span class="status-dot teal"></span>Məndə</span>`
            : uAvail
            ? `<span class="tag-badge tag-avail"><span class="status-dot green"></span>Hazır</span>`
            : `<span class="tag-badge tag-inuse"><span class="status-dot amber"></span>${uHolder ? escapeHtml(uHolder.name.split(' ')[0]) : 'Əldə'}</span>`;
          let uBtn = '';
          if (bulkSelectMode && uAvail) {
            uBtn = `<button type="button" class="btn-grab-touch" style="padding:5px 10px; font-size:11px; ${uChecked ? 'background:var(--green);' : ''}" onclick="toggleBulkCode('${u.code}')">${uChecked ? 'Seçildi' : '+ Seç'}</button>`;
          } else if (uMine) {
            uBtn = `<button type="button" class="mg-return-btn" style="padding:5px 10px; font-size:11px;" onclick="openReturnConfirmSheet('${u.code}')">Qaytar</button>`;
          } else if (uAvail) {
            uBtn = `<button type="button" class="btn-grab-touch" style="padding:5px 11px; font-size:11px;" onclick="executeOneTouchGrab('${u.code}')">Götür</button>`;
          } else {
            uBtn = `<button type="button" class="btn-transfer-touch" style="padding:5px 10px; font-size:11px;" onclick="openTransferSheet('${u.code}')">Təhvil al</button>`;
          }
          return `
            <div class="gear-unit-row ${uChecked ? 'bulk-selected' : ''}" onclick="${(bulkSelectMode && uAvail) ? `toggleBulkCode('${u.code}')` : `openGearDetails('${u.code}')`}">
              <div style="display:flex; align-items:center; gap:8px; min-width:0; flex:1;">
                <span class="mono" style="font-weight:700; font-size:12px;">#${String(u.unit_number).padStart(2, '0')}</span>
                <span class="gr-code-pill">${escapeHtml(u.code)}</span>
                ${uBadge}
              </div>
              ${uBtn}
            </div>
          `;
        }).join('')}
      </div>
    ` : '';

    return `
      <div class="gear-row gear-tile gear-group-card ${availUnits.length > 0 ? 'is-avail' : (mineUnits.length > 0 ? 'is-mine' : 'is-inuse')}" onclick="toggleModelDropdown('${safeKeyAttr}')">
        <div style="display:flex; align-items:center; justify-content:space-between; gap:10px; flex-wrap:wrap; width:100%;">
          <div style="display:flex; align-items:center; gap:10px; min-width:0; flex:1;">
            <div class="gr-icon">${icon}</div>
            <div style="min-width:0;">
              <div class="gr-title">${escapeHtml(grp.name)} <span class="tag-badge" style="font-size:10.5px; margin-left:4px; background:var(--bg-slot);">${units.length} ədəd</span></div>
              <div class="gr-meta" style="margin-top:4px;">
                <span class="tag-badge tag-avail"><span class="status-dot green"></span>${availUnits.length} hazır</span>
                ${mineUnits.length ? `<span class="tag-badge tag-avail"><span class="status-dot teal"></span>${mineUnits.length} məndə</span>` : ''}
                ${inUseUnits.length ? `<span class="tag-badge tag-inuse"><span class="status-dot amber"></span>${inUseUnits.length} əldə</span>` : ''}
              </div>
            </div>
          </div>
          <div class="gear-group-header-actions">
            ${primaryBtn}
            <button type="button" class="gear-dropdown-btn ${isExpanded ? 'open' : ''}" onclick="event.stopPropagation(); toggleModelDropdown('${safeKeyAttr}')">
              <span>${isExpanded ? 'Bağla' : `Siyahı (${units.length})`}</span>
              <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" style="transform:rotate(${isExpanded ? '180deg' : '0deg'}); transition:transform 0.16s;"><path d="m6 9 6 6 6-6"/></svg>
            </button>
          </div>
        </div>
        ${unitsHtml}
      </div>
    `;
  }).join('');
  updateBulkBar();
}

function toggleBulkSelectMode() {
  if (CURRENT_USER?.role === 'VIEWER') {
    showToast("Viewer rejimində avadanlıq seçmək olmaz", "warn");
    return;
  }
  bulkSelectMode = !bulkSelectMode;
  if (!bulkSelectMode) selectedBulkCodes.clear();
  const btn = document.getElementById('btn-bulk-select-toggle');
  const row = document.getElementById('bulk-toolbar-row');
  if (btn) btn.classList.toggle('active', bulkSelectMode);
  if (row) row.classList.toggle('hidden', !bulkSelectMode);
  renderCatalog();
}

function toggleBulkCode(code) {
  if (selectedBulkCodes.has(code)) selectedBulkCodes.delete(code);
  else selectedBulkCodes.add(code);
  vibrate([15]);
  renderCatalog();
}

function selectAllVisibleAvailable() {
  const search = (document.getElementById('catalog-search-input')?.value || '').trim();
  (STATE.items || []).forEach(item => {
    if (item.status !== 'available') return;
    if (activeCatalogCat !== 'all' && item.category !== activeCatalogCat) return;
    if (search && scorePrefixMatch(item, search) === 0) return;
    selectedBulkCodes.add(item.code);
  });
  renderCatalog();
}

function clearBulkSelection() {
  selectedBulkCodes.clear();
  bulkSelectMode = false;
  document.getElementById('btn-bulk-select-toggle')?.classList.remove('active');
  document.getElementById('bulk-toolbar-row')?.classList.add('hidden');
  renderCatalog();
}

function updateBulkBar() {
  const bar = document.getElementById('bulk-action-bar');
  const cntEl = document.getElementById('bulk-selected-count');
  if (!bar || !cntEl) return;
  if (selectedBulkCodes.size > 0) {
    cntEl.textContent = selectedBulkCodes.size;
    bar.classList.remove('hidden');
  } else {
    bar.classList.add('hidden');
  }
}

async function executeBulkCheckout() {
  if (!CURRENT_USER || selectedBulkCodes.size === 0) return;
  vibrate([40, 20, 60]);
  try {
    const res = await apiFetch('/api/action/bulk-checkout', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ item_codes: Array.from(selectedBulkCodes) })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Xəta baş verdi');

    triggerConfetti();
    showToast(data.message, "success");
    clearBulkSelection();
    await fetchAppState();
    renderAllViews();
  } catch (err) {
    showToast(err.message, "error");
  }
}

function openBulkReturnSheet() {
  if (!CURRENT_USER) return;
  const myItems = (STATE.items || []).filter(i => i.current_holder_id === CURRENT_USER.id);
  if (myItems.length === 0) {
    showToast("Üzərinizdə qaytarılacaq avadanlıq yoxdur", "warn");
    return;
  }

  const listEl = document.getElementById('bulk-return-list');
  listEl.innerHTML = myItems.map(item => `
    <label class="bulk-ret-row">
      <input type="checkbox" class="bulk-ret-chk" value="${item.code}" checked>
      <span style="font-size:18px;">${CATEGORY_ICONS[item.category] || '📦'}</span>
      <div style="flex:1; min-width:0;">
        <div style="font-size:13px; font-weight:800; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">${item.name} #${String(item.unit_number).padStart(2, '0')}</div>
        <span class="gr-code-pill">${item.code}</span>
      </div>
    </label>
  `).join('');

  const picker = document.getElementById('bulk-return-studio-picker');
  picker.innerHTML = (STATE.studios || []).map(s => `
    <option value="${s.id}" ${s.id === 's1' ? 'selected' : ''}>${s.name}</option>
  `).join('');

  openSheet('sheet-bulk-return');
}

function toggleAllBulkReturnChecks() {
  const chks = Array.from(document.querySelectorAll('.bulk-ret-chk'));
  const allChecked = chks.length > 0 && chks.every(c => c.checked);
  chks.forEach(c => { c.checked = !allChecked; });
}

async function executeBulkReturn() {
  const codes = Array.from(document.querySelectorAll('.bulk-ret-chk:checked')).map(c => c.value);
  if (codes.length === 0) {
    showToast("Qaytarmaq üçün ən azı 1 avadanlıq seçin", "warn");
    return;
  }
  const studioId = document.getElementById('bulk-return-studio-picker')?.value || 's1';
  vibrate([50]);
  closeAllSheets();

  try {
    const res = await apiFetch('/api/action/bulk-return', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ item_codes: codes, studio_id: studioId })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Xəta baş verdi');

    triggerConfetti();
    showToast(data.message, "success");
    await fetchAppState();
    renderAllViews();
  } catch (err) {
    showToast(err.message, "error");
  }
}

async function executeBulkHandover(codes, fromUserName) {
  if (!CURRENT_USER || !codes || !codes.length) return;
  const ok = window.confirm(`${fromUserName} üzərindəki bütün ${codes.length} ədəd avadanlığı bir dəfəlik öz adınıza təhvil almaq istəyirsiniz?`);
  if (!ok) return;

  vibrate([40, 20, 60]);
  try {
    const res = await apiFetch('/api/action/bulk-handover', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ item_codes: codes })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Xəta baş verdi');

    triggerConfetti();
    showToast(data.message, "success");
    await fetchAppState();
    renderAllViews();
  } catch (err) {
    showToast(err.message, "error");
  }
}

function setCatalogCategory(cat) {
  activeCatalogCat = cat;
  renderCatalog();
  vibrate([15]);
}

async function executeOneTouchGrab(itemCode) {
  if (!CURRENT_USER) return;
  if (CURRENT_USER.role === 'VIEWER') {
    showToast("Viewer rejimindəsiniz — avadanlıq götürmək icazəniz yoxdur", "warn");
    return;
  }

  vibrate([40, 20, 60]);

  try {
    const res = await apiFetch('/api/action/checkout', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        item_code: itemCode,
        user_id: CURRENT_USER.id
      })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Xəta baş verdi');

    triggerConfetti();
    showToast(getRandomCheer() + " " + data.message, "success");
    await fetchAppState();
    renderAllViews();
  } catch(err) {
    showToast(err.message, "error");
  }
}

// ==================== 3. KİMDƏ NƏ VAR? (PEER-TO-PEER) ====================

function renderPeopleView() {
  const container = document.getElementById('people-container');
  if (!container) return;

  const users = STATE.users || [];
  container.innerHTML = users.map(user => {
    const userGear = (STATE.items || []).filter(i => i.current_holder_id === user.id);
    const isMe = user.id === CURRENT_USER?.id;

    let gearListHtml = '';
    if (userGear.length === 0) {
      gearListHtml = `<div style="font-size:12px; color:var(--text-muted); font-style:italic;">Hazırda üzərində avadanlıq yoxdur</div>`;
    } else {
      gearListHtml = userGear.map(item => {
        const icon = CATEGORY_ICONS[item.category] || '📦';
        const actionBtn = isMe 
          ? `<button class="mg-return-btn" onclick="event.stopPropagation(); openReturnConfirmSheet('${item.code}')">↩ Qaytar</button>`
          : `<button class="btn-transfer-touch" onclick="event.stopPropagation(); openTransferSheet('${item.code}')">🤝 MƏNƏ KEÇDİ</button>`;

        return `
          <div class="emp-item-row" onclick="openGearDetails('${item.code}')">
            <span style="font-size:18px;">${icon}</span>
            <div style="flex:1; min-width:0;">
              <div style="font-size:13px; font-weight:800; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">
                ${item.name} #${item.unit_number}
              </div>
              <span style="font-family:monospace; font-size:10px; color:var(--orange);">${item.code}</span>
            </div>
            ${actionBtn}
          </div>
        `;
      }).join('');
    }

    const bulkTakeAllBtn = (!isMe && userGear.length >= 2 && CURRENT_USER?.role !== 'VIEWER')
      ? `<button type="button" class="btn-transfer-touch" style="width:100%; margin:8px 0 0; padding:9px;" onclick='executeBulkHandover(${JSON.stringify(userGear.map(g => g.code))}, "${user.name.replace(/"/g, '\\"')}")'>🤝 Hamısını Təhvil Al (${userGear.length} ədəd)</button>`
      : '';

    return `
      <div class="employee-card">
        <div class="emp-header">
          <div class="emp-ava">${renderUserAvatar(user.avatar, 36)}</div>
          <div style="flex:1; min-width:0;">
            <div class="emp-name">${user.name} ${isMe ? '<span style="color:var(--orange); font-size:12px;">(Siz)</span>' : ''}</div>
            <span class="u-role-pill ${getRoleBadgeClass(user.role)}">${user.role || 'OPERATOR'}</span>
          </div>
          ${!isMe ? `<button type="button" class="btn-upload-avatar" style="padding:5px 9px; font-size:11px; margin-right:6px;" onclick="openDirectChatWith('${user.id}')">💬 Yaz</button>` : ''}
          <div class="emp-gear-count">${userGear.length} ədəd</div>
        </div>
        <div class="emp-items-grid">
          ${gearListHtml}
        </div>
        ${bulkTakeAllBtn}
      </div>
    `;
  }).join('');
}

function openTransferSheet(itemCode) {
  if (CURRENT_USER?.role === 'VIEWER') {
    showToast("Viewer rejimindəsiniz — təhvil almaq icazəniz yoxdur", "warn");
    return;
  }

  const item = (STATE.items || []).find(i => i.code === itemCode);
  if (!item) return;

  pendingTransferItem = item;
  transferDefectBlob = null;
  document.getElementById('transfer-modal-gear-title').textContent = `${item.name} #${item.unit_number} (${item.code})`;

  const prevHolder = item.current_holder_id ? STATE.users.find(u => u.id === item.current_holder_id) : null;
  document.getElementById('transfer-modal-prev-owner').textContent = prevHolder ? prevHolder.name : 'Naməlum';
  document.getElementById('transfer-modal-cond').textContent = item.condition === 'good' ? '✅ Sağlam' : '⚠️ Qüsur var';

  // Reset defect box
  document.getElementById('transfer-defect-box').classList.add('hidden');
  document.getElementById('transfer-defect-desc').value = '';
  document.getElementById('transfer-defect-img').style.display = 'none';
  document.getElementById('transfer-defect-ph').style.display = 'block';

  openSheet('sheet-transfer');
}

function toggleTransferDefectBox() {
  const box = document.getElementById('transfer-defect-box');
  box.classList.toggle('hidden');
}

async function previewTransferDefectPhoto(e) {
  const file = e.target.files && e.target.files[0];
  if (!file) return;
  const compressed = await compressImageFile(file, 1280);
  transferDefectBlob = compressed;
  const img = document.getElementById('transfer-defect-img');
  img.src = URL.createObjectURL(compressed);
  img.style.display = 'block';
  document.getElementById('transfer-defect-ph').style.display = 'none';
  e.target.value = '';
  showToast("📷 Zədə şəkli əlavə edildi", "success");
}

async function executeCleanTransfer() {
  await executeHandoverRequest(true);
}

async function executeDefectTransfer() {
  await executeHandoverRequest(false);
}

async function executeHandoverRequest(isClean) {
  if (!pendingTransferItem || !CURRENT_USER) return;

  let note = "";
  let photoUrl = null;

  if (!isClean) {
    note = document.getElementById('transfer-defect-desc').value.trim();
    if (!note && !transferDefectBlob) {
      showToast("Zəhmət olmasa zədə şəklini çəkin və ya qeyd yazın", "warn");
      return;
    }
    if (transferDefectBlob) {
      const fd = new FormData();
      fd.append("file", transferDefectBlob, "defect.jpg");
      const upRes = await apiFetch("/api/upload-photo", { method: "POST", body: fd });
      const upData = await upRes.json();
      if (!upRes.ok) throw new Error(upData.detail || 'Zədə şəkli yüklənmədi');
      photoUrl = upData.url;
    }
  }

  vibrate([50]);
  closeAllSheets();

  try {
    const res = await apiFetch('/api/action/handover', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        item_code: pendingTransferItem.code,
        to_user_id: CURRENT_USER.id,
        condition_confirmed: isClean,
        damage_note: note,
        damage_photo_url: photoUrl
      })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Xəta baş verdi');

    if (isClean) triggerConfetti();
    showToast(data.message, "success");
    await fetchAppState();
    renderAllViews();
  } catch(err) {
    showToast(err.message, "error");
  }
}

// ==================== 4. DƏSTLƏR / KITS (ATOMIC CHECKOUT & RETURN & EDIT) ====================

let pendingReturnKitId = null;
let editingKitId = null;

function getHeldKitUnits(kit) {
  if (!CURRENT_USER || !kit) return [];
  return (STATE.items || []).filter(i =>
    i.current_holder_id === CURRENT_USER.id &&
    (i.active_kit_id === kit.id || (i.last_action_by || '').includes(`(${kit.name})`))
  );
}

function renderKitsView() {
  const container = document.getElementById('kits-container');
  if (!container) return;

  const kits = STATE.kits || [];
  if (kits.length === 0) {
    container.innerHTML = `<div style="text-align:center; padding:30px; color:var(--text-muted); font-size:13px;">Hələlik heç bir dəst yaradılmayıb</div>`;
    return;
  }

  const canModifyKit = CURRENT_USER?.role !== 'VIEWER';

  container.innerHTML = kits.map(kit => {
    const componentsHtml = (kit.items || []).map(ki => `
      <span class="kit-pill">${ki.quantity}× ${escapeHtml(ki.model_name)}</span>
    `).join('');

    const myKitUnits = getHeldKitUnits(kit);

    let actionBtnHtml = '';
    if (myKitUnits.length > 0) {
      actionBtnHtml += `
        <button class="kit-btn-grab" style="background:linear-gradient(135deg,#10b981,#059669); color:white; box-shadow:0 5px 18px var(--green-glow); margin-bottom:6px;" onclick="openKitReturnSheet('${kit.id}')">
          ↩️ DƏSTİ QAYTAR (${myKitUnits.length} ədəd)
        </button>
      `;
    }

    if (kit.is_available) {
      actionBtnHtml += `
        <button class="kit-btn-grab ready" onclick="executeKitCheckout('${kit.id}')">
          🎒 DƏSTİ 1 TOXUNUŞLA GÖTÜR
        </button>
      `;
    } else if (myKitUnits.length === 0) {
      const missingDetails = (kit.missing_items || []).map(m => `${m.model} (lazım: ${m.needed}, anbarda: ${m.available})`).join(', ');
      actionBtnHtml += `
        <button class="kit-btn-grab missing" onclick="showMissingKitAlert('${escapeHtml(missingDetails)}')">
          ⚠️ DƏST NATAMAMDIR (Çatışmayan var)
        </button>
      `;
    }

    const addBtnHtml = canModifyKit
      ? `<button type="button" class="kit-add-btn" onclick="openKitAddItemModal('${kit.id}')">➕ Əlavə Et</button>`
      : '';

    return `
      <div class="kit-card">
        <div class="kit-header-row">
          <div class="kit-header" style="margin-bottom:0; flex:1;">
            <div class="kit-icon">${kit.icon || '🎒'}</div>
            <div>
              <div class="kit-title">${escapeHtml(kit.name)}</div>
              <div class="kit-desc">${escapeHtml(kit.description || '')}</div>
            </div>
          </div>
          ${addBtnHtml}
        </div>
        <div class="kit-components" style="margin-top:10px;">
          ${componentsHtml}
        </div>
        ${actionBtnHtml}
      </div>
    `;
  }).join('');
}

function openKitReturnSheet(kitId) {
  const kit = (STATE.kits || []).find(k => k.id === kitId);
  if (!kit) return;
  const heldUnits = getHeldKitUnits(kit);
  if (heldUnits.length === 0) {
    showToast("Bu dəst üzrə üzərinizdə aktiv avadanlıq tapılmadı", "warn");
    return;
  }
  pendingReturnKitId = kitId;
  document.getElementById('kit-return-desc').innerHTML = `<strong>${escapeHtml(kit.name)}</strong> dəstindəki bütün <strong>${heldUnits.length}</strong> ədəd avadanlığı təhvil vermək istəyirsiniz?`;

  const picker = document.getElementById('kit-return-studio-picker');
  picker.innerHTML = (STATE.studios || []).map(s => `
    <option value="${s.id}" ${s.id === 's1' ? 'selected' : ''}>${escapeHtml(s.name)}</option>
  `).join('');

  openSheet('sheet-kit-return');
}

async function confirmKitReturn() {
  if (!pendingReturnKitId) return;
  const studioId = document.getElementById('kit-return-studio-picker')?.value || 's1';
  closeAllSheets();
  vibrate([50]);

  try {
    const res = await apiFetch('/api/action/kit/return', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ kit_id: pendingReturnKitId, studio_id: studioId })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Dəst qaytarılmadı');

    triggerConfetti();
    showToast(data.message, 'success');
    pendingReturnKitId = null;
    await fetchAppState();
    renderAllViews();
  } catch (err) {
    showToast(err.message, 'error');
  }
}

const kitPickerState = {
  create: { cat: 'all' },
  add: { cat: 'all' }
};
let kitBuilderSelected = []; // [{ category, model_name, quantity }]

function getGroupedModelsForPicker(query = '', cat = 'all') {
  const modelMap = {};
  (STATE.items || []).forEach(it => {
    if (cat !== 'all' && it.category !== cat) return;
    if (!modelMap[it.name]) {
      modelMap[it.name] = { name: it.name, code: it.code, category: it.category, count: 0 };
    }
    modelMap[it.name].count += 1;
  });
  let list = Object.values(modelMap).sort((a, b) => a.name.localeCompare(b.name));
  const q = (query || '').trim();
  if (q) {
    list = list
      .map(m => ({ m, score: scorePrefixMatch(m, q) }))
      .filter(x => x.score > 0)
      .sort((a, b) => b.score - a.score || a.m.name.localeCompare(b.m.name))
      .map(x => x.m);
  }
  return list;
}

function setKitPickerCategory(mode, cat) {
  kitPickerState[mode].cat = cat;
  renderKitPickerList(mode);
}

function renderKitPickerList(mode) {
  const isCreate = mode === 'create';
  const searchEl = document.getElementById(isCreate ? 'kit-create-search-input' : 'kit-add-search-input');
  const chipsEl = document.getElementById(isCreate ? 'kit-create-cat-chips' : 'kit-add-cat-chips');
  const listEl = document.getElementById(isCreate ? 'kit-create-picker-list' : 'kit-add-picker-list');
  if (!chipsEl || !listEl) return;

  const activeCat = kitPickerState[mode].cat || 'all';
  const cats = Object.keys(CATEGORY_ICONS).filter(c => (STATE.items || []).some(i => i.category === c));
  chipsEl.innerHTML = `<div class="filter-chip ${activeCat === 'all' ? 'active' : ''}" style="padding:6px 11px; font-size:11px;" onclick="setKitPickerCategory('${mode}', 'all')">Hamısı</div>` +
    cats.map(c => `<div class="filter-chip ${activeCat === c ? 'active' : ''}" style="padding:6px 11px; font-size:11px;" onclick="setKitPickerCategory('${mode}', '${c}')">${escapeHtml(c)}</div>`).join('');

  const models = getGroupedModelsForPicker(searchEl ? searchEl.value : '', activeCat);
  if (models.length === 0) {
    listEl.innerHTML = `<div style="text-align:center; padding:18px; color:var(--text-muted); font-size:12px;">Uyğun model tapılmadı</div>`;
    return;
  }

  const selectedModelAdd = document.getElementById('kit-add-model-select')?.value || '';
  listEl.innerHTML = models.map(m => {
    const icon = CATEGORY_ICONS[m.category] || '📦';
    const safeNameAttr = m.name.replace(/'/g, "\\'");
    const inCreateQty = isCreate ? (kitBuilderSelected.find(x => x.model_name === m.name)?.quantity || 0) : 0;
    const isSelectedAdd = !isCreate && selectedModelAdd === m.name;
    const rightBadge = isCreate
      ? (inCreateQty > 0 ? `<span class="tag-badge tag-avail">${inCreateQty}× seçilib</span>` : `<span class="kit-picker-add-pill">+ Əlavə et</span>`)
      : (isSelectedAdd ? `<span class="tag-badge tag-avail">Seçildi</span>` : `<span class="tag-badge" style="background:var(--bg-slot);">${m.count} ədəd</span>`);
    const clickFn = isCreate ? `addModelToCreateKit('${safeNameAttr}')` : `selectModelForAddKit('${safeNameAttr}')`;
    return `
      <div class="kit-picker-row ${isSelectedAdd || inCreateQty > 0 ? 'selected' : ''}" onclick="${clickFn}">
        <div class="kit-picker-icon">${icon}</div>
        <div style="flex:1; min-width:0;">
          <div style="font-size:13px; font-weight:700; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">${escapeHtml(m.name)}</div>
          <div style="font-size:11px; color:var(--text-muted);">${escapeHtml(m.category)} · ${m.count} ədəd</div>
        </div>
        ${rightBadge}
      </div>
    `;
  }).join('');
}

function selectModelForAddKit(modelName) {
  const inp = document.getElementById('kit-add-model-select');
  if (inp) inp.value = modelName;
  renderKitPickerList('add');
}

function openKitAddItemModal(kitId) {
  const kit = (STATE.kits || []).find(k => k.id === kitId);
  if (!kit) return;
  editingKitId = kitId;
  document.getElementById('kit-edit-title').textContent = `${kit.icon || '🎒'} ${kit.name}`;

  const curBox = document.getElementById('kit-edit-current-items');
  curBox.innerHTML = (kit.items || []).map(ki => `
    <span class="kit-pill" style="display:inline-flex; align-items:center; gap:6px;">
      <span>${ki.quantity}× ${escapeHtml(ki.model_name)}</span>
      <button type="button" style="background:none; border:none; color:var(--red); font-weight:900; cursor:pointer; padding:0;" onclick="removeKitItemFromKit('${escapeHtml(ki.model_name)}')" title="Dəstdən çıxar">✕</button>
    </span>
  `).join('') || `<span style="font-size:12px; color:var(--text-muted);">Hələlik boşdur</span>`;

  kitPickerState.add.cat = 'all';
  const searchEl = document.getElementById('kit-add-search-input');
  if (searchEl) searchEl.value = '';
  const firstModel = getGroupedModelsForPicker('', 'all')[0]?.name || '';
  document.getElementById('kit-add-model-select').value = firstModel;
  document.getElementById('kit-add-qty-input').value = 1;
  renderKitPickerList('add');

  openSheet('sheet-kit-add-item');
}

async function saveAddKitItem() {
  if (!editingKitId) return;
  const model = document.getElementById('kit-add-model-select')?.value;
  const qty = parseInt(document.getElementById('kit-add-qty-input')?.value) || 1;
  if (!model) return;
  const sampleItem = (STATE.items || []).find(i => i.name === model);
  const category = sampleItem ? sampleItem.category : 'Digər';

  try {
    const res = await apiFetch(`/api/kits/${encodeURIComponent(editingKitId)}/add-items`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ items: [{ category, model_name: model, quantity: qty }] })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Əlavə edilmədi');

    showToast(data.message, 'success');
    await fetchAppState();
    renderAllViews();
    openKitAddItemModal(editingKitId);
  } catch (err) {
    showToast(err.message, 'error');
  }
}

async function removeKitItemFromKit(modelName) {
  if (!editingKitId) return;
  try {
    const res = await apiFetch(`/api/kits/${encodeURIComponent(editingKitId)}/remove-item`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ model_name: modelName })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Silinmədi');

    showToast(data.message, 'success');
    await fetchAppState();
    renderAllViews();
    openKitAddItemModal(editingKitId);
  } catch (err) {
    showToast(err.message, 'error');
  }
}

function showMissingKitAlert(details) {
  showToast(`Diqqət! Dəst natamamdır: ${details}`, "error");
  vibrate([80, 50, 80]);
}

async function executeKitCheckout(kitId) {
  if (!CURRENT_USER) return;
  if (CURRENT_USER.role === 'VIEWER') {
    showToast("Viewer rejimindəsiniz — dəst götürmək icazəniz yoxdur", "warn");
    return;
  }

  vibrate([50, 30, 80]);

  try {
    const res = await apiFetch('/api/action/kit/checkout', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        kit_id: kitId,
        user_id: CURRENT_USER.id
      })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.message || data.detail || 'Dəst götürülə bilmədi');

    triggerConfetti();
    showToast(data.message, "success");
    await fetchAppState();
    renderAllViews();
  } catch(err) {
    showToast(err.message, "error");
  }
}

// ==================== 5. ZƏDƏLƏR VƏ TƏMİR İDARƏETMƏSİ ====================

function renderDamagesView() {
  const container = document.getElementById('damages-container');
  if (!container) return;

  const damages = STATE.damages || [];
  const isAdmin = CURRENT_USER?.role === 'ADMIN';
  const hasResolved = damages.some(d => d.resolved);
  const clearBtn = document.getElementById('btn-clear-resolved-damages');
  if (clearBtn) {
    clearBtn.classList.toggle('hidden', !(isAdmin && hasResolved));
  }

  if (damages.length === 0) {
    container.innerHTML = `<div style="text-align:center; padding:30px; color:var(--text-muted); font-size:13px;">Qeydə alınmış heç bir zədə yoxdur, bütün texnikalar saz vəziyyətdədir! 🎉</div>`;
    return;
  }

  container.innerHTML = damages.map(d => {
    const isResolved = d.resolved;
    const photoHtml = d.photo_url ? `<img src="${mediaUrl(d.photo_url)}" style="width:100%; max-height:160px; object-fit:cover; border-radius:10px; margin-top:8px;">` : '';
    const dateFormatted = new Date(d.created_at).toLocaleString('az-AZ', { dateStyle: 'short', timeStyle: 'short' });

    let resolveAction = '';
    if (isResolved) {
      const delBtn = isAdmin
        ? `<button type="button" class="btn-upload-avatar" style="padding:4px 8px; font-size:11px; color:var(--red); margin-left:8px;" onclick="deleteDamageRecord('${d.id}')">🗑️ Tarixçədən Sil</button>`
        : '';
      resolveAction = `
        <div style="margin-top:8px; padding:8px 12px; background:var(--green-bg); border:1px solid rgba(0,230,118,0.3); border-radius:10px; font-size:11px; color:var(--green); font-weight:800; display:flex; align-items:center; justify-content:space-between; gap:6px; flex-wrap:wrap;">
          <span>✅ Təmir edildi (${escapeHtml(d.resolved_by || 'Texnik')} · ${new Date(d.resolved_at).toLocaleDateString('az-AZ')})</span>
          ${delBtn}
        </div>
      `;
    } else {
      resolveAction = `
        <button class="sheet-btn green" style="margin-top:10px; padding:10px; font-size:13px;" onclick="executeResolveDamage('${d.id}')">
          ✅ TƏMİR OLUNDU / ZƏDƏ HƏLL EDİLDİ
        </button>
      `;
    }

    return `
      <div style="background:var(--bg-card); border:1px solid ${isResolved ? 'var(--border-color)' : 'rgba(255,77,79,0.35)'}; border-radius:16px; padding:14px; margin-bottom:10px;">
        <div style="display:flex; justify-content:space-between; align-items:flex-start;">
          <div>
            <span style="font-family:monospace; font-weight:900; color:var(--orange); font-size:12px;">${d.item_code}</span>
            <span style="font-weight:800; font-size:14px; margin-left:6px;">${d.item_name} #${d.unit_number || ''}</span>
          </div>
          <span class="tag-badge ${isResolved ? 'tag-avail' : 'tag-dmg'}">${isResolved ? '✅ Təmirli' : (d.severity || 'Zədə')}</span>
        </div>

        <div style="font-size:13px; color:var(--red); font-weight:600; margin:6px 0;">"${escapeHtml(d.description || 'İzahat yoxdur')}"</div>

        <div style="font-size:11px; color:var(--text-muted); line-height:1.5;">
          <div>👤 <strong>Bildirən:</strong> ${escapeHtml(d.reported_by_name)}</div>
          <div>⚠️ <strong>Məsuliyyətli şəxs:</strong> <span style="color:var(--red); font-weight:800;">${escapeHtml(d.responsible_user_name || 'Naməlum')}</span></div>
          <div>🕒 <strong>Tarix:</strong> ${dateFormatted}</div>
        </div>

        ${photoHtml}
        ${resolveAction}
      </div>
    `;
  }).join('');
}

async function deleteDamageRecord(damageId) {
  if (!window.confirm("Təmir olunmuş bu qeydi tarixçədən silmək istədiyinizə əminsiniz?")) return;
  try {
    const res = await apiFetch(`/api/damages/delete/${encodeURIComponent(damageId)}`, { method: 'POST' });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Silmək olmadı');
    showToast(data.message, 'success');
    await fetchAppState();
    renderAllViews();
  } catch (err) {
    showToast(err.message, 'error');
  }
}

async function clearResolvedDamages() {
  if (!window.confirm("Bütün təmir olunmuş qeydləri tarixçədən birdəfəlik silmək istədiyinizə əminsiniz?")) return;
  try {
    const res = await apiFetch('/api/damages/clear-resolved', { method: 'POST' });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Silmək olmadı');
    showToast(data.message, 'success');
    await fetchAppState();
    renderAllViews();
  } catch (err) {
    showToast(err.message, 'error');
  }
}

async function executeResolveDamage(damageId) {
  if (!CURRENT_USER) return;
  vibrate([50]);

  try {
    const res = await apiFetch('/api/action/resolve-damage', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        damage_id: damageId,
        user_id: CURRENT_USER.id,
        note: 'Təmir edildi və saz vəziyyətə gətirildi'
      })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Xəta baş verdi');

    triggerConfetti();
    showToast(data.message, "success");
    await fetchAppState();
    renderAllViews();
  } catch(err) {
    showToast(err.message, "error");
  }
}

function openReportDamageSheet() {
  damageReportBlob = null;
  document.getElementById('dmg-report-desc').value = '';
  document.getElementById('dmg-report-img').style.display = 'none';
  document.getElementById('dmg-report-ph').style.display = 'block';

  // Populate gear select
  const select = document.getElementById('dmg-report-gear-select');
  select.innerHTML = (STATE.items || []).map(i => `
    <option value="${i.code}">${i.code} — ${i.name} #${i.unit_number}</option>
  `).join('');

  openSheet('sheet-damage-report');
}

async function previewDamagePhoto(e) {
  const file = e.target.files && e.target.files[0];
  if (!file) return;
  const compressed = await compressImageFile(file, 1280);
  damageReportBlob = compressed;
  const img = document.getElementById('dmg-report-img');
  img.src = URL.createObjectURL(compressed);
  img.style.display = 'block';
  document.getElementById('dmg-report-ph').style.display = 'none';
  e.target.value = '';
  showToast("📷 Zədə şəkli seçildi", "success");
}

async function submitDamageReport() {
  const itemCode = document.getElementById('dmg-report-gear-select').value;
  const severity = document.getElementById('dmg-report-severity').value;
  const desc = document.getElementById('dmg-report-desc').value.trim();

  if (!desc && !damageReportBlob) {
    showToast("Zəhmət olmasa zədə şəklini çəkin və ya təsvir edin", "warn");
    return;
  }

  const fd = new FormData();
  fd.append("item_code", itemCode);
  fd.append("user_id", CURRENT_USER?.id || "u1");
  fd.append("severity", severity);
  fd.append("description", desc || "Zədə qeydə alındı");
  if (damageReportBlob) {
    fd.append("photo", damageReportBlob, "dmg.jpg");
  }

  vibrate([50]);
  closeAllSheets();

  try {
    const res = await apiFetch('/api/action/report-damage', {
      method: 'POST',
      body: fd
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Xəta baş verdi');

    showToast("Zədə aktı rəsmi olaraq qeydə alındı!", "success");
    await fetchAppState();
    renderAllViews();
  } catch(err) {
    showToast(err.message, "error");
  }
}

// ==================== 6. STUDİYALAR VƏ MƏKANLAR ====================

function renderStudiosView() {
  const container = document.getElementById('studios-container');
  if (!container) return;

  const studios = STATE.studios || [];
  container.innerHTML = studios.map(s => {
    const inStudio = (STATE.items || []).filter(i => i.current_location === s.id && i.status !== 'in_use');
    const stationary = (STATE.items || []).filter(i => i.home_location === s.id && i.is_stationary);

    let pinNote = '';
    if (s.id === 's2') pinNote = `<div style="font-size:11px; color:var(--orange); font-weight:800; margin-top:4px;">📌 4 Ədəd Kamera Ştativi Daimi Buradadır</div>`;
    else if (stationary.length) pinNote = `<div style="font-size:11px; color:var(--blue); font-weight:800; margin-top:4px;">📌 ${stationary.length} ədəd stasionar quraşdırılmış texnika</div>`;

    return `
      <div class="employee-card">
        <div style="display:flex; justify-content:space-between; align-items:center;">
          <div style="font-size:16px; font-weight:900;">${s.name}</div>
          <div class="emp-gear-count">${inStudio.length} avadanlıq</div>
        </div>
        <div style="font-size:12px; color:var(--text-muted); margin-top:2px;">${s.description || ''}</div>
        ${pinNote}
      </div>
    `;
  }).join('');
}

// ==================== 7. TARİXÇƏ (YALNIZ ADMIN AUDIT LOG) ====================

function formatHistoryActionLabel(h) {
  if (h.action === 'checkout') return `📤 <strong>${escapeHtml(h.user_name || 'Əməkdaş')}</strong> anbardan götürdü${h.note ? ` · <span style="color:var(--text-muted);">${escapeHtml(h.note)}</span>` : ''}`;
  if (h.action === 'handover') return `🤝 <strong>${escapeHtml(h.from_user_name || 'S1 Anbar')}</strong> ➔ <strong>${escapeHtml(h.to_user_name || 'Əməkdaş')}</strong> təhvil aldı`;
  if (h.action === 'return') return `↩️ <strong>${escapeHtml(h.user_name || 'Əməkdaş')}</strong> ➔ ${escapeHtml(h.studio_name || 'S1 — Fatimiyyə')} qaytardı`;
  if (h.action === 'kit_checkout') return `🎒 <strong>${escapeHtml(h.user_name || 'Əməkdaş')}</strong> dəstlə götürdü (${escapeHtml(h.note || '')})`;
  if (h.action === 'kit_return') return `🎒 <strong>${escapeHtml(h.user_name || 'Əməkdaş')}</strong> dəsti qaytardı (${escapeHtml(h.studio_name || 'S1')})`;
  if (h.action === 'damage_resolved') return `✅ <strong>${escapeHtml(h.user_name || 'Texnik')}</strong> zədəni həll etdi`;
  if (h.action === 'delete_item') return `🗑️ <strong>${escapeHtml(h.user_name || 'Admin')}</strong> bazadan sildi`;
  if (h.action === 'status_change') return `⚙️ <strong>${escapeHtml(h.user_name || 'Admin')}</strong> statusu dəyişdi: ${escapeHtml(h.note || '')}`;
  return `⚠️ <strong>${escapeHtml(h.user_name || 'Əməkdaş')}</strong> qüsur qeyd etdi: ${escapeHtml(h.note || '')}`;
}

function openAdminHistoryTab() {
  if (CURRENT_USER?.role !== 'ADMIN') {
    showToast("Avadanlıq tarixçəsini yalnız Admin görə bilər!", "error");
    return;
  }
  switchNavTab('history');
  renderHistoryView();
}

function renderHistoryView() {
  const container = document.getElementById('history-container');
  if (!container) return;

  if (CURRENT_USER?.role !== 'ADMIN') {
    container.innerHTML = `<div style="text-align:center; padding:30px; color:var(--red); font-weight:700; font-size:13px;">🔒 Bu bölmə yalnız Admin üçündür</div>`;
    return;
  }

  const search = normalizeSearchText(document.getElementById('history-search-input')?.value || '');
  let history = STATE.history || [];
  if (search) {
    history = history.filter(h =>
      normalizeSearchText(h.item_code).startsWith(search) ||
      normalizeSearchText(h.item_name).startsWith(search) ||
      normalizeSearchText(h.user_name).startsWith(search) ||
      normalizeSearchText(h.item_name).includes(search) ||
      normalizeSearchText(h.user_name).includes(search) ||
      normalizeSearchText(h.from_user_name).includes(search) ||
      normalizeSearchText(h.to_user_name).includes(search)
    );
  }

  if (history.length === 0) {
    container.innerHTML = `<div style="text-align:center; padding:30px; color:var(--text-muted); font-size:13px;">Uyğun tarixçə qeydi tapılmadı</div>`;
    return;
  }

  container.innerHTML = history.slice(0, 150).map(h => {
    const date = new Date(h.timestamp).toLocaleDateString('az-AZ', { day: 'numeric', month: 'short', year: 'numeric' });
    const time = new Date(h.timestamp).toLocaleTimeString('az-AZ', { hour: '2-digit', minute: '2-digit' });

    return `
      <div style="background:var(--bg-surface); border:1px solid var(--border-color); border-left:3px solid var(--orange); border-radius:0 12px 12px 0; padding:10px 14px; margin-bottom:8px; font-size:12px;">
        <div style="display:flex; justify-content:space-between; align-items:center; gap:8px; margin-bottom:4px;">
          <div>
            <span class="gr-code-pill">${escapeHtml(h.item_code || '')}</span>
            <strong style="margin-left:4px;">${escapeHtml(h.item_name || '')} ${h.unit_number ? '#' + String(h.unit_number).padStart(2, '0') : ''}</strong>
          </div>
          <div style="display:flex; align-items:center; gap:6px;">
            <span style="font-size:10px; color:var(--text-muted); font-weight:600;">${date} · ${time}</span>
            <button type="button" class="chat-del-btn" onclick="deleteHistoryEntry('${h.id}')" title="Tarixçədən sil">🗑️</button>
          </div>
        </div>
        <div>${formatHistoryActionLabel(h)}</div>
      </div>
    `;
  }).join('');
}

async function deleteHistoryEntry(historyId) {
  if (!window.confirm("Bu tarixçə qeydini silmək istəyirsiniz?")) return;
  try {
    const res = await apiFetch(`/api/history/delete/${encodeURIComponent(historyId)}`, { method: 'POST' });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Silinmədi');
    await fetchAppState();
    renderAllViews();
  } catch (err) {
    showToast(err.message, 'error');
  }
}

async function clearDamageHistoryLogs() {
  if (!window.confirm("Bütün zədə və təmir tarixçə qeydlərini silmək istəyirsiniz?")) return;
  try {
    const res = await apiFetch('/api/history/clear-damage-logs', { method: 'POST' });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Təmizlənmədi');
    showToast(data.message, 'success');
    await fetchAppState();
    renderAllViews();
  } catch (err) {
    showToast(err.message, 'error');
  }
}

// ==================== 8. ADMIN ACTIONS (CREATE KIT, ADD GEAR, BACKUP) ====================

function renderKitBuilderSelected() {
  const container = document.getElementById('kit-builder-items-list');
  if (!container) return;
  if (kitBuilderSelected.length === 0) {
    container.innerHTML = `<div style="font-size:12px; color:var(--text-muted); padding:8px 10px; background:var(--bg-slot); border-radius:10px;">Aşağıdakı siyahıdan dəstə əlavə etmək üçün avadanlıqlara toxunun</div>`;
    return;
  }
  container.innerHTML = kitBuilderSelected.map((it, idx) => `
    <div class="kit-selected-row">
      <div style="flex:1; min-width:0; font-size:13px; font-weight:700; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">${escapeHtml(it.model_name)}</div>
      <div class="kit-qty-stepper">
        <button type="button" onclick="adjustCreateKitQty(${idx}, -1)">−</button>
        <span class="mono">${it.quantity}</span>
        <button type="button" onclick="adjustCreateKitQty(${idx}, 1)">+</button>
      </div>
      <button type="button" onclick="removeCreateKitModel(${idx})" style="background:transparent; border:none; color:var(--red); font-size:15px; font-weight:800; cursor:pointer; padding:4px;">✕</button>
    </div>
  `).join('');
}

function addModelToCreateKit(modelName) {
  const sampleItem = (STATE.items || []).find(i => i.name === modelName);
  const existing = kitBuilderSelected.find(x => x.model_name === modelName);
  if (existing) {
    existing.quantity += 1;
  } else {
    kitBuilderSelected.push({ category: sampleItem ? sampleItem.category : 'Digər', model_name: modelName, quantity: 1 });
  }
  renderKitBuilderSelected();
  renderKitPickerList('create');
}

function adjustCreateKitQty(idx, delta) {
  const row = kitBuilderSelected[idx];
  if (!row) return;
  row.quantity = Math.max(1, row.quantity + delta);
  renderKitBuilderSelected();
  renderKitPickerList('create');
}

function removeCreateKitModel(idx) {
  kitBuilderSelected.splice(idx, 1);
  renderKitBuilderSelected();
  renderKitPickerList('create');
}

function openCreateKitModal() {
  document.getElementById('new-kit-name').value = '';
  document.getElementById('new-kit-desc').value = '';
  kitBuilderSelected = [];
  kitPickerState.create.cat = 'all';
  const searchEl = document.getElementById('kit-create-search-input');
  if (searchEl) searchEl.value = '';
  renderKitBuilderSelected();
  renderKitPickerList('create');
  openSheet('sheet-create-kit');
}

async function saveNewKit() {
  const name = document.getElementById('new-kit-name').value.trim();
  const desc = document.getElementById('new-kit-desc').value.trim();
  if (!name) {
    showToast("Zəhmət olmasa dəstin adını yazın", "warn");
    return;
  }

  const items = kitBuilderSelected.map(it => ({
    category: it.category,
    model_name: it.model_name,
    quantity: it.quantity || 1
  }));

  if (items.length === 0) {
    showToast("Dəstə ən azı 1 avadanlıq əlavə edin", "warn");
    return;
  }

  closeAllSheets();

  try {
    const res = await apiFetch('/api/kits/create', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        name: name,
        description: desc,
        icon: '🎒',
        user_id: CURRENT_USER.id,
        items: items
      })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Xəta');

    showToast("Dəst uğurla yaradıldı!", "success");
    await fetchAppState();
    renderAllViews();
  } catch(err) {
    showToast(err.message, "error");
  }
}

function openAddGearModal() {
  document.getElementById('add-gear-name').value = '';
  document.getElementById('add-gear-prefix').value = '';
  document.getElementById('add-gear-count').value = 1;
  openSheet('sheet-add-gear');
}

async function saveNewGear() {
  const cat = document.getElementById('add-gear-cat').value;
  const name = document.getElementById('add-gear-name').value.trim();
  const prefix = document.getElementById('add-gear-prefix').value.trim().toUpperCase();
  const count = parseInt(document.getElementById('add-gear-count').value) || 1;

  if (!name || !prefix) {
    showToast("Model və kod prefiksini qeyd edin", "warn");
    return;
  }

  closeAllSheets();

  try {
    const res = await apiFetch('/api/items/create', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        category: cat,
        name: name,
        code_prefix: prefix,
        count: count,
        home_location: 's1',
        is_stationary: false,
        user_id: CURRENT_USER.id
      })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Xəta');

    showToast(data.message, "success");
    await fetchAppState();
    renderAllViews();
  } catch(err) {
    showToast(err.message, "error");
  }
}

function exportDatabaseBackup() {
  const token = getAuthToken();
  window.open(apiUrl('/api/backup?token=' + encodeURIComponent(token)), '_blank');
  showToast("Baza nüsxəsi yüklənir...", "success");
}

async function importDatabaseBackup(input) {
  const file = input?.files && input.files[0];
  if (!file) return;
  if (!window.confirm("Mövcud bazanı seçdiyiniz backup (.db) faylı ilə əvəz etmək istədiyinizə əminsiniz?")) {
    input.value = '';
    return;
  }
  const fd = new FormData();
  fd.append('file', file);
  try {
    const res = await apiFetch('/api/backup/restore', { method: 'POST', body: fd });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Bərpa xətası');
    showToast(data.message, 'success');
    await fetchAppState();
    renderAllViews();
  } catch (err) {
    showToast(err.message, 'error');
  } finally {
    input.value = '';
  }
}

// ==================== 9. USER MANAGEMENT & PROFILE ====================

let selectedProfileAvatar = null;
const AVATAR_PRESETS = [
  '👑', '🎬', '📹', '💡', '🛠️', '🎙️',
  '🎧', '📸', '⚡', '🎯', '🕶️', '🚀',
  '⭐', '🔥', '🦁', '🦅', '🐺', '🦾',
  '👔', '🎩', '🎨', '💼', '💻', '🔮'
];

function getRoleOptionsList(includeAdmin) {
  const roles = [
    { val: 'OPERATOR', label: '📹 OPERATOR' },
    { val: 'İŞIQ RƏSSAMI', label: '💡 İŞIQ RƏSSAMI' },
    { val: 'TEXNİK', label: '🛠️ TEXNİK' },
    { val: 'REJİSSOR', label: '🎬 REJİSSOR' },
    { val: 'VIEWER', label: '👁️ VIEWER' }
  ];
  if (includeAdmin) {
    roles.splice(4, 0, { val: 'ADMIN', label: '👑 ADMIN' });
  }
  return roles;
}

function openProfileSheet() {
  if (!CURRENT_USER) return;
  selectedProfileAvatar = CURRENT_USER.avatar || '👑';
  document.getElementById('prof-ava-lg').innerHTML = renderUserAvatar(selectedProfileAvatar, 64);
  document.getElementById('prof-name-input').value = CURRENT_USER.name || '';

  // Restrict ADMIN option ONLY to existing ADMIN users
  const isAdmin = CURRENT_USER.role === 'ADMIN';
  const roleSelect = document.getElementById('prof-role-select');
  const availableRoles = getRoleOptionsList(isAdmin);
  roleSelect.innerHTML = availableRoles.map(r => `<option value="${r.val}">${r.label}</option>`).join('');
  roleSelect.value = CURRENT_USER.role || 'OPERATOR';
  onProfileRoleChange();

  // Render emoji picker presets
  const grid = document.getElementById('avatar-emoji-grid');
  if (grid) {
    grid.innerHTML = AVATAR_PRESETS.map(em => `
      <div class="avatar-emoji-item ${em === selectedProfileAvatar ? 'selected' : ''}" onclick="selectAvatarPreset('${em}')">
        ${em}
      </div>
    `).join('');
  }

  // Hide picker & password boxes by default
  const pickerBox = document.getElementById('avatar-picker-box');
  if (pickerBox) pickerBox.style.display = 'none';

  const pwBox = document.getElementById('profile-password-box');
  if (pwBox) pwBox.classList.add('hidden');
  const oldPwInp = document.getElementById('prof-old-pass');
  if (oldPwInp) {
    oldPwInp.value = '';
    oldPwInp.style.display = CURRENT_USER.has_password ? 'block' : 'none';
  }
  const newPwInp = document.getElementById('prof-new-pass');
  if (newPwInp) newPwInp.value = '';

  // Toggle admin batch edit button
  const adminBtn = document.getElementById('btn-admin-edit-all');
  if (adminBtn) {
    adminBtn.style.display = isAdmin ? 'block' : 'none';
  }

  openSheet('sheet-profile');
}

function toggleProfilePasswordBox() {
  const pwBox = document.getElementById('profile-password-box');
  if (pwBox) pwBox.classList.toggle('hidden');
}

async function changeOwnPassword() {
  if (!CURRENT_USER) return;
  const oldPw = document.getElementById('prof-old-pass')?.value.trim() || '';
  const newPw = document.getElementById('prof-new-pass')?.value.trim() || '';

  if (newPw.length < 4) {
    showToast("Yeni şifrə ən azı 4 simvol olmalıdır!", "warn");
    return;
  }

  try {
    const res = await apiFetch('/api/auth/change-password', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        current_password: oldPw,
        new_password: newPw
      })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Şifrə dəyişdirilə bilmədi');

    CURRENT_USER.has_password = true;
    localStorage.setItem('tc_user', JSON.stringify(CURRENT_USER));
    document.getElementById('profile-password-box').classList.add('hidden');
    document.getElementById('prof-old-pass').value = '';
    document.getElementById('prof-new-pass').value = '';
    showToast(data.message || "Şifrəniz yeniləndi! 🔒", "success");
    await fetchAppState();
  } catch (err) {
    showToast(err.message, "error");
  }
}

function toggleAvatarPicker() {
  const pickerBox = document.getElementById('avatar-picker-box');
  if (!pickerBox) return;
  pickerBox.style.display = (pickerBox.style.display === 'none' || !pickerBox.style.display) ? 'block' : 'none';
}

function selectAvatarPreset(emoji) {
  selectedProfileAvatar = emoji;
  document.getElementById('prof-ava-lg').innerHTML = renderUserAvatar(selectedProfileAvatar, 64);
  document.querySelectorAll('.avatar-emoji-item').forEach(el => {
    el.classList.toggle('selected', el.textContent.trim() === emoji);
  });
  showToast("Loqo seçildi: " + emoji, "success");
}

async function handleAvatarFileUpload(event) {
  const file = event.target.files && event.target.files[0];
  if (!file) return;

  showToast("Şəkil hazırlanır və yüklənir...", "success");
  try {
    const compressed = await compressImageFile(file, 512);
    const formData = new FormData();
    formData.append('file', compressed, 'avatar.jpg');

    const res = await apiFetch('/api/upload-photo', {
      method: 'POST',
      body: formData
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Yükləmə xətası');

    selectedProfileAvatar = data.url;
    document.getElementById('prof-ava-lg').innerHTML = renderUserAvatar(selectedProfileAvatar, 64);
    showToast("Şəkil uğurla seçildi! İndi Yadda Saxla basın", "success");
  } catch (err) {
    showToast("Şəkil yüklənmədi: " + err.message, "error");
  } finally {
    event.target.value = '';
  }
}

function onProfileRoleChange() {
  const wrap = document.getElementById('prof-successor-wrap');
  const sel = document.getElementById('prof-successor-select');
  const lbl = document.getElementById('prof-successor-label');
  const roleVal = document.getElementById('prof-role-select')?.value;
  if (!wrap || !sel || !CURRENT_USER) return;

  const steppingDown = CURRENT_USER.role === 'ADMIN' && roleVal && roleVal !== 'ADMIN';
  if (!steppingDown) {
    wrap.classList.add('hidden');
    return;
  }

  const others = (STATE.users || []).filter(u => u.id !== CURRENT_USER.id);
  const otherAdmins = others.filter(u => u.role === 'ADMIN');
  const candidates = others.filter(u => u.role !== 'ADMIN');

  if (otherAdmins.length > 0) {
    if (lbl) lbl.textContent = '👑 İstəsəniz yerinizə əlavə yeni Admin seçə bilərsiniz:';
    sel.innerHTML = `<option value="">— Ehtiyac yoxdur (başqa Admin var) —</option>` +
      candidates.map(u => `<option value="${u.id}">${escapeHtml(u.name)} (${escapeHtml(u.role || 'OPERATOR')})</option>`).join('');
  } else {
    if (lbl) lbl.textContent = '👑 Adminlikdən çıxırsınız — yerinizə yeni Admin seçin:';
    sel.innerHTML = candidates.map(u => `<option value="${u.id}">${escapeHtml(u.name)} (${escapeHtml(u.role || 'OPERATOR')})</option>`).join('');
  }
  wrap.classList.remove('hidden');
}

async function savePersonalProfile() {
  if (!CURRENT_USER) return;
  const nameVal = document.getElementById('prof-name-input').value.trim();
  const roleVal = document.getElementById('prof-role-select').value;

  if (!nameVal) {
    showToast("Ad və soyad boş ola bilməz!", "error");
    return;
  }

  if (roleVal === 'ADMIN' && CURRENT_USER.role !== 'ADMIN') {
    showToast("ADMIN rolunu yalnız mövcud Admin təyin edə bilər!", "error");
    return;
  }

  const avatarVal = selectedProfileAvatar || CURRENT_USER.avatar || '👤';
  const payloadUsers = [{
    id: CURRENT_USER.id,
    name: nameVal,
    role: roleVal,
    avatar: avatarVal
  }];

  if (CURRENT_USER.role === 'ADMIN' && roleVal !== 'ADMIN') {
    const otherAdmins = (STATE.users || []).filter(u => u.id !== CURRENT_USER.id && u.role === 'ADMIN');
    const successorId = document.getElementById('prof-successor-select')?.value || '';
    if (otherAdmins.length === 0 && !successorId) {
      showToast("Adminlikdən çıxmaq üçün yerinizə yeni Admin seçməlisiniz!", "warn");
      return;
    }
    if (successorId) {
      const succ = (STATE.users || []).find(u => u.id === successorId);
      if (succ) {
        payloadUsers.push({
          id: succ.id,
          name: succ.name,
          role: 'ADMIN',
          avatar: succ.avatar || '👤'
        });
      }
    }
  }

  try {
    const res = await apiFetch('/api/users/update', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        users: payloadUsers
      })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Xəta baş verdi');

    CURRENT_USER.name = nameVal;
    CURRENT_USER.role = roleVal;
    CURRENT_USER.avatar = avatarVal;
    localStorage.setItem('tc_user', JSON.stringify(CURRENT_USER));

    closeAllSheets();
    showToast("Profil məlumatlarınız yeniləndi! 🎉", "success");
    await fetchAppState();
    updateUserHeader();
    renderAllViews();
  } catch(err) {
    showToast("Yadda saxlamaq olmadı: " + err.message, "error");
  }
}

async function switchUserAccount() {
  const token = getAuthToken();
  if (token) {
    fetch(apiUrl('/api/auth/logout'), { method: 'POST', headers: { 'X-Auth-Token': token } }).catch(() => {});
  }
  closeAllSheets();
  localStorage.removeItem('tc_token');
  localStorage.removeItem('tc_user');
  AUTH_TOKEN = null;
  CURRENT_USER = null;
  document.getElementById('main-app').classList.add('hidden');
  await fetchAppState();
  showSplash();
}

function openEditUsersModal() {
  if (CURRENT_USER?.role !== 'ADMIN') {
    showToast("Bu bölməyə yalnız Admin daxil ola bilər!", "error");
    return;
  }
  closeAllSheets();
  const container = document.getElementById('edit-users-list-container');
  const roles = getRoleOptionsList(true);

  container.innerHTML = (STATE.users || []).map(u => {
    const lockIcon = u.has_password ? '🔒' : '🆕';
    const resetBtn = (u.id !== CURRENT_USER.id && u.has_password)
      ? `<button type="button" title="Şifrəni sıfırla" onclick="adminResetUserPassword('${u.id}', '${u.name.replace(/'/g, "\\'")}')" style="padding:6px 8px; background:rgba(255,107,0,0.15); border:1px solid rgba(255,107,0,0.4); color:var(--orange); border-radius:8px; font-size:11px; font-weight:800; cursor:pointer;">🔑</button>`
      : '';
    return `
      <div style="background:var(--bg-card); border-radius:12px; padding:10px; display:flex; gap:6px; align-items:center;">
        <span style="font-size:20px; width:28px; text-align:center;">${renderUserAvatar(u.avatar, 24)}</span>
        <span style="font-size:12px;" title="${u.has_password ? 'Şifrəli' : 'Şifrə təyin edilməyib'}">${lockIcon}</span>
        <input type="text" id="edit-user-name-${u.id}" class="search-input" value="${u.name}" style="flex:1; min-width:80px; padding:8px 8px; font-size:13px;">
        <select id="edit-user-role-${u.id}" style="padding:8px 6px; background:var(--bg-surface); border:1px solid var(--border-color); border-radius:8px; color:var(--text-primary); font-size:11px; outline:none;">
          ${roles.map(r => `<option value="${r.val}" ${u.role === r.val ? 'selected' : ''}>${r.label}</option>`).join('')}
        </select>
        ${resetBtn}
      </div>
    `;
  }).join('');
  openSheet('sheet-edit-users');
}

async function adminResetUserPassword(targetUserId, userName) {
  const ok = window.confirm(`${userName} üçün şifrəni sıfırlamaq istəyirsiniz?\nNövbəti girişdə özü yeni şifrə təyin edəcək.`);
  if (!ok) return;

  try {
    const res = await apiFetch('/api/auth/admin-reset-password', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ target_user_id: targetUserId })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Xəta baş verdi');

    showToast(data.message, "success");
    await fetchAppState();
    openEditUsersModal();
  } catch (err) {
    showToast(err.message, "error");
  }
}

async function saveUpdatedUsers() {
  const updated = (STATE.users || []).map(u => {
    const nameVal = document.getElementById(`edit-user-name-${u.id}`)?.value.trim();
    const roleVal = document.getElementById(`edit-user-role-${u.id}`)?.value;
    return {
      ...u,
      name: nameVal || u.name,
      role: roleVal || u.role
    };
  });

  if (!updated.some(u => u.role === 'ADMIN')) {
    showToast("Sistemdə ən azı 1 nəfər ADMIN qalmalıdır!", "warn");
    return;
  }

  try {
    const res = await apiFetch('/api/users/update', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ users: updated })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Yeniləmək olmadı');

    closeAllSheets();
    showToast("İstifadəçi məlumatları yeniləndi", "success");
    await fetchAppState();
    if (CURRENT_USER && STATE.users) {
      CURRENT_USER = STATE.users.find(u => u.id === CURRENT_USER.id) || CURRENT_USER;
      localStorage.setItem('tc_user', JSON.stringify(CURRENT_USER));
    }
    updateUserHeader();
    renderAllViews();
  } catch(err) {
    showToast(err.message, "error");
  }
}

// ==================== HELPERS, CONFETTI & UI ====================

function switchNavTab(tabName, pushHist = true) {
  document.querySelectorAll('.tab-pane').forEach(p => p.classList.remove('active'));
  document.querySelectorAll('.nav-tab-btn').forEach(b => b.classList.remove('active'));

  const targetPane = document.getElementById('tab-' + tabName);
  if (targetPane) targetPane.classList.add('active');

  const targetBtn = document.querySelector(`.nav-tab-btn[data-tab="${tabName}"]`);
  if (targetBtn) {
    targetBtn.classList.add('active');
  } else if (['studios', 'damages', 'admin', 'history'].includes(tabName)) {
    document.getElementById('nav-btn-more')?.classList.add('active');
  }

  if (pushHist && window.history && window.history.pushState && tabName !== 'catalog') {
    try { window.history.pushState({ tcTab: tabName }, ''); } catch (e) {}
  }

  vibrate([15]);
  window.scrollTo({ top: 0, behavior: 'smooth' });
}

function openSheet(sheetId) {
  const el = document.getElementById(sheetId);
  if (el) {
    el.classList.add('active');
    if (window.history && window.history.pushState) {
      try { window.history.pushState({ tcSheet: sheetId }, ''); } catch (e) {}
    }
  }
}

function closeAllSheets() {
  document.querySelectorAll('.sheet-overlay').forEach(s => s.classList.remove('active'));
}

window.addEventListener('popstate', () => {
  const activeSheets = document.querySelectorAll('.sheet-overlay.active');
  if (activeSheets.length > 0) {
    closeAllSheets();
    return;
  }
  const curPane = document.querySelector('.tab-pane.active');
  if (curPane && curPane.id !== 'tab-catalog') {
    switchNavTab('catalog', false);
  }
});

function quickReturnFlow() {
  if (!CURRENT_USER) return;
  const myItems = (STATE.items || []).filter(i => i.current_holder_id === CURRENT_USER.id);
  if (myItems.length === 0) {
    showToast("Hazırda üzərinizdə qaytarılacaq avadanlıq yoxdur", "warn");
    return;
  }
  if (myItems.length === 1) {
    openReturnConfirmSheet(myItems[0].code);
  } else {
    openBulkReturnSheet();
  }
}

function toggleTheme() {
  const cur = document.body.getAttribute('data-theme') || 'light';
  const next = cur === 'light' ? 'dark' : 'light';
  document.body.setAttribute('data-theme', next);
  localStorage.setItem('tc_theme_v10', next);
  const metaTheme = document.querySelector('meta[name="theme-color"]');
  if (metaTheme) metaTheme.setAttribute('content', next === 'light' ? '#F6F8FC' : '#090B10');
  vibrate([20]);
}

function showToast(msg, type = "success") {
  const t = document.getElementById('toast');
  const icon = document.getElementById('toast-icon');
  const text = document.getElementById('toast-text');

  icon.textContent = type === 'success' ? '✅' : type === 'error' ? '❌' : '⚡';
  text.textContent = msg;
  t.className = `toast show ${type}`;

  setTimeout(() => {
    t.className = 'toast';
  }, 3200);
}

function vibrate(pattern) {
  if (navigator.vibrate) navigator.vibrate(pattern);
}

function getRandomCheer() {
  return CHEER_MESSAGES[Math.floor(Math.random() * CHEER_MESSAGES.length)];
}

function triggerConfetti() {
  const canvas = document.getElementById('confetti-canvas');
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  canvas.width = window.innerWidth;
  canvas.height = window.innerHeight;

  const particles = [];
  const colors = ['#ff6b00', '#ff8533', '#00e676', '#38bdf8', '#c084fc', '#ffffff'];

  for (let i = 0; i < 70; i++) {
    particles.push({
      x: canvas.width / 2 + (Math.random() - 0.5) * 80,
      y: canvas.height * 0.4,
      vx: (Math.random() - 0.5) * 12,
      vy: -Math.random() * 12 - 4,
      size: Math.random() * 7 + 3,
      color: colors[Math.floor(Math.random() * colors.length)],
      rotation: Math.random() * 360,
      rv: (Math.random() - 0.5) * 8,
      life: 1
    });
  }

  function frame() {
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    let active = false;
    particles.forEach(p => {
      if (p.life <= 0) return;
      active = true;
      p.x += p.vx;
      p.y += p.vy;
      p.vy += 0.35;
      p.rotation += p.rv;
      p.life -= 0.016;

      ctx.save();
      ctx.translate(p.x, p.y);
      ctx.rotate(p.rotation * Math.PI / 180);
      ctx.fillStyle = p.color;
      ctx.globalAlpha = p.life;
      ctx.fillRect(-p.size / 2, -p.size / 2, p.size, p.size * 0.6);
      ctx.restore();
    });
    if (active) requestAnimationFrame(frame);
    else ctx.clearRect(0, 0, canvas.width, canvas.height);
  }
  frame();
}

function populateDropdowns() {
  // studio & category dropdowns ready
}

// ==================== GEAR DETAILS & DELETION ====================

let currentDetailItemCode = null;

function openGearDetails(itemCode) {
  const item = (STATE.items || []).find(i => i.code === itemCode);
  if (!item) return;

  currentDetailItemCode = itemCode;

  const icon = CATEGORY_ICONS[item.category] || '📦';
  document.getElementById('gd-icon').innerHTML = icon;
  document.getElementById('gd-name').textContent = `${item.name} #${String(item.unit_number).padStart(2, '0')}`;
  document.getElementById('gd-code').textContent = item.code;
  document.getElementById('gd-cat').textContent = item.category;

  // Condition
  let condText = 'İdeal (Qüsursuz)';
  if (item.condition === 'minor_defect') condText = '⚠️ Kiçik Qüsur';
  else if (item.condition === 'broken') condText = '💔 Sınıq / Təmirdə';
  document.getElementById('gd-condition').textContent = condText;

  // Holder / Status
  const isAvail = item.status === 'available';
  const isMine = item.current_holder_id === CURRENT_USER?.id;
  const holder = item.current_holder_id ? (STATE.users || []).find(u => u.id === item.current_holder_id) : null;
  const holderName = holder ? holder.name : 'Naməlum';

  document.getElementById('gd-holder').textContent = isAvail ? 'Anbar (Baza)' : holderName;

  let pillHtml = '';
  if (isMine) pillHtml = `<span class="tag-badge tag-avail">📸 Məndədir</span>`;
  else if (isAvail) pillHtml = `<span class="tag-badge tag-avail">✅ Anbarda</span>`;
  else pillHtml = `<span class="tag-badge tag-inuse">🔴 ${holderName} əlindədir</span>`;
  
  const statusPillEl = document.getElementById('gd-status-pill');
  if (statusPillEl) {
    statusPillEl.outerHTML = `<span id="gd-status-pill">${pillHtml}</span>`;
  }

  // Primary Action Buttons
  const actionsContainer = document.getElementById('gd-primary-actions');
  let btns = '';
  if (isMine) {
    btns = `<button class="sheet-btn orange" onclick="closeAllSheets(); openReturnConfirmSheet('${item.code}')">↩ Anbara Qaytar</button>`;
  } else if (isAvail) {
    btns = `<button class="sheet-btn orange" onclick="closeAllSheets(); executeOneTouchGrab('${item.code}')">✋ Bir Toxunuşla Götür</button>`;
  } else {
    btns = `<button class="sheet-btn orange" onclick="closeAllSheets(); openTransferSheet('${item.code}')">🤝 Təhvil Al</button>`;
  }
  if (actionsContainer) {
    actionsContainer.innerHTML = btns;
  }

  // Admin-only per-item history timeline & delete button
  const isAdmin = CURRENT_USER?.role === 'ADMIN';
  const adminActions = document.getElementById('gd-admin-actions');
  if (adminActions) {
    adminActions.style.display = isAdmin ? 'flex' : 'none';
  }

  const histSection = document.getElementById('gd-history-section');
  const histList = document.getElementById('gd-history-list');
  const histCount = document.getElementById('gd-history-count');
  if (histSection && histList) {
    if (isAdmin) {
      histSection.style.display = 'block';
      histList.innerHTML = `<div style="font-size:11px; color:var(--text-muted); padding:6px 0;">⏳ Tarixçə yüklənir...</div>`;
      if (histCount) histCount.textContent = '';
      loadAdminItemHistory(itemCode);
    } else {
      histSection.style.display = 'none';
      histList.innerHTML = '';
    }
  }

  openSheet('sheet-gear-detail');
}

async function loadAdminItemHistory(itemCode) {
  const histList = document.getElementById('gd-history-list');
  const histCount = document.getElementById('gd-history-count');
  if (!histList || CURRENT_USER?.role !== 'ADMIN') return;

  try {
    const res = await apiFetch(`/api/admin/item-history/${encodeURIComponent(itemCode)}`);
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Tarixçə yüklənmədi');

    const rows = data.history || [];
    if (histCount) histCount.textContent = `${rows.length} qeyd`;
    if (rows.length === 0) {
      histList.innerHTML = `<div style="font-size:11px; color:var(--text-muted); padding:6px 0;">Bu avadanlıq üzrə hələlik əməliyyat qeydi yoxdur.</div>`;
      return;
    }

    histList.innerHTML = rows.map(h => {
      const dt = new Date(h.timestamp);
      const dateStr = dt.toLocaleDateString('az-AZ', { day: 'numeric', month: 'short' });
      const timeStr = dt.toLocaleTimeString('az-AZ', { hour: '2-digit', minute: '2-digit' });
      return `
        <div style="background:var(--bg-base); border:1px solid var(--border-color); border-left:3px solid var(--orange); border-radius:0 10px 10px 0; padding:8px 10px; font-size:11px;">
          <div style="color:var(--text-muted); font-size:10px; font-weight:700; margin-bottom:2px;">🕒 ${dateStr} · ${timeStr}</div>
          <div>${formatHistoryActionLabel(h)}</div>
        </div>
      `;
    }).join('');
  } catch (err) {
    histList.innerHTML = `<div style="font-size:11px; color:var(--red);">Xəta: ${err.message}</div>`;
  }
}

async function confirmDeleteCurrentGear() {
  if (!currentDetailItemCode) return;
  await deleteGearItem(currentDetailItemCode);
}

async function deleteGearItem(itemCode) {
  const item = (STATE.items || []).find(i => i.code === itemCode);
  const displayName = item ? `${item.name} (${item.code})` : itemCode;

  const confirmed = window.confirm(`DİQQƏT: '${displayName}' avadanlığını bazadan birdəfəlik silmək istədiyinizə əminsiniz?\n\nBu əməliyyat geri qaytarıla bilməz!`);
  if (!confirmed) return;

  try {
    const userId = CURRENT_USER?.id || '';
    const res = await apiFetch(`/api/items/delete/${encodeURIComponent(itemCode)}?user_id=${encodeURIComponent(userId)}`, {
      method: 'POST'
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Silmək mümkün olmadı');

    closeAllSheets();
    showToast(data.message || `'${displayName}' bazadan silindi`, "success");
    await fetchAppState();
    renderAllViews();

    // If manage gear sheet was open, refresh its list
    const manageSheet = document.getElementById('sheet-manage-gear');
    if (manageSheet && manageSheet.classList.contains('active')) {
      renderManageGearList();
    }
  } catch(err) {
    showToast("Xəta: " + err.message, "error");
  }
}

function openManageGearModal() {
  closeAllSheets();
  const searchInput = document.getElementById('manage-gear-search');
  if (searchInput) searchInput.value = '';
  renderManageGearList();
  openSheet('sheet-manage-gear');
}

function renderManageGearList() {
  const container = document.getElementById('manage-gear-list-container');
  if (!container) return;
  const countEl = document.getElementById('mg-total-count');
  const search = (document.getElementById('manage-gear-search')?.value || '').trim();

  let items = (STATE.items || []);
  if (countEl) countEl.textContent = `Cəmi: ${items.length} ədəd`;

  if (search) {
    items = items
      .map(i => ({ item: i, score: scorePrefixMatch(i, search) }))
      .filter(e => e.score > 0)
      .sort((a, b) => b.score - a.score)
      .map(e => e.item);
  }

  if (items.length === 0) {
    container.innerHTML = `<div style="text-align:center; padding:24px; color:var(--text-muted); font-size:13px;">Avadanlıq tapılmadı</div>`;
    return;
  }

  container.innerHTML = items.map(item => {
    const icon = CATEGORY_ICONS[item.category] || '📦';
    const isAvail = item.status === 'available';
    const holder = item.current_holder_id ? (STATE.users || []).find(u => u.id === item.current_holder_id) : null;
    const statusText = isAvail ? 'Anbarda' : (holder ? holder.name : 'İstifadədə');

    return `
      <div style="background:var(--bg-card); border:1px solid var(--border-color); border-radius:12px; padding:10px 12px; display:flex; align-items:center; gap:10px;">
        <div style="font-size:22px; width:28px; text-align:center;">${icon}</div>
        <div style="flex:1; min-width:0;">
          <div style="font-size:13px; font-weight:800; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">
            ${item.name} #${String(item.unit_number).padStart(2, '0')}
          </div>
          <div style="font-size:11px; color:var(--text-muted); display:flex; gap:6px; align-items:center; margin-top:2px;">
            <span style="font-family:monospace; color:var(--orange); font-weight:700;">${item.code}</span>
            <span>·</span>
            <span>${statusText}</span>
          </div>
        </div>
        <button class="sheet-btn" style="width:auto; padding:6px 12px; font-size:11px; font-weight:800; background:rgba(239,68,68,0.15); border:1px solid rgba(239,68,68,0.4); color:#f87171;" onclick="deleteGearItem('${item.code}')">
          🗑️ Sil
        </button>
      </div>
    `;
  }).join('');
}

function filterManageGearList() {
  renderManageGearList();
}

// ==================== TEAM & DIRECT CHAT (v14.0 TELEGRAM RICH MEDIA) ====================

let activeChatChannel = 'general';
let chatMessagesCache = [];
let chatChannelMetaCache = {};
let pendingChatMediaFile = null;     // File or Blob
let pendingChatMediaKind = null;     // 'image' | 'video' | 'voice' | 'file'
let pendingChatMediaName = '';
let pendingChatMediaPreviewUrl = null;
let pendingChatGear = null; // { code, name }
let mediaRecorderRef = null;
let voiceChunks = [];
let voiceRecTimer = null;
let voiceRecSeconds = 0;

function formatBytes(bytes) {
  const b = Number(bytes || 0);
  if (!b) return '';
  if (b < 1024) return `${b} B`;
  if (b < 1024 * 1024) return `${Math.round(b / 1024)} KB`;
  return `${(b / (1024 * 1024)).toFixed(1)} MB`;
}

function formatDuration(sec) {
  const s = Math.max(0, Math.floor(sec || 0));
  const m = Math.floor(s / 60);
  const r = s % 60;
  return `${m}:${String(r).padStart(2, '0')}`;
}

function escapeHtml(str) {
  return String(str || '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function getDmChannelId(uidA, uidB) {
  const pair = [uidA, uidB].sort();
  return `dm:${pair[0]}:${pair[1]}`;
}

function getSeenMap() {
  try {
    return JSON.parse(localStorage.getItem('tc_chat_seen_map') || '{}');
  } catch (e) {
    return {};
  }
}

function markChannelSeen(channel, lastId) {
  const seen = getSeenMap();
  if (lastId) seen[channel] = lastId;
  if (STATE.chat_meta && STATE.chat_meta.latest_id) {
    seen.__global_latest = STATE.chat_meta.latest_id;
  }
  try {
    localStorage.setItem('tc_chat_seen_map', JSON.stringify(seen));
  } catch (e) {}
  updateChatBadges();
}

function updateChatBadges() {
  const hdrDot = document.getElementById('hdr-chat-badge');
  const navBadge = document.getElementById('nav-chat-badge');
  if (!hdrDot || !navBadge || !CURRENT_USER) return;

  const meta = STATE.chat_meta;
  const chatOpen = document.getElementById('tab-chat')?.classList.contains('active');
  const seen = getSeenMap();

  const hasUnread = Boolean(
    meta &&
    meta.latest_id &&
    meta.latest_sender_id !== CURRENT_USER.id &&
    seen.__global_latest !== meta.latest_id &&
    !chatOpen
  );

  if (hasUnread) {
    hdrDot.classList.remove('hidden');
    navBadge.textContent = '1';
    navBadge.classList.remove('hidden');
  } else {
    hdrDot.classList.add('hidden');
    navBadge.classList.add('hidden');
  }
}

function openChatTab(channel) {
  if (channel) activeChatChannel = channel;
  switchNavTab('chat');
  updateChatHeaderTitle();
  renderChatChannelsBar();
  loadChatMessages(true);
}

function openDirectChatWith(userId) {
  if (!CURRENT_USER || !userId || userId === CURRENT_USER.id) {
    openChatTab('general');
    return;
  }
  openChatTab(getDmChannelId(CURRENT_USER.id, userId));
}

function selectChatChannel(channel) {
  activeChatChannel = channel || 'general';
  updateChatHeaderTitle();
  renderChatChannelsBar();
  loadChatMessages(true);
}

function updateChatHeaderTitle() {
  const titleEl = document.getElementById('chat-channel-title');
  const subEl = document.getElementById('chat-channel-sub');
  if (!titleEl || !subEl) return;

  if (activeChatChannel === 'general') {
    titleEl.textContent = '🌐 Ümumi Komanda Çatı';
    subEl.textContent = 'Bütün studiya heyəti ilə canlı yazışma';
    return;
  }
  if (activeChatChannel.startsWith('dm:') && CURRENT_USER) {
    const parts = activeChatChannel.split(':');
    const otherId = parts[1] === CURRENT_USER.id ? parts[2] : parts[1];
    const other = (STATE.users || []).find(u => u.id === otherId);
    titleEl.textContent = other ? `💬 ${other.name}` : '💬 Şəxsi Söhbət';
    subEl.textContent = other ? `${other.role || 'OPERATOR'} ilə şəxsi yazışma` : 'Şəxsi kanal';
  }
}

function renderChatChannelsBar() {
  const bar = document.getElementById('chat-channels-bar');
  if (!bar || !CURRENT_USER) return;

  const seen = getSeenMap();
  const genMeta = chatChannelMetaCache['general'];
  const genUnread = genMeta && genMeta.last_id && seen['general'] !== genMeta.last_id && activeChatChannel !== 'general';

  let html = `
    <button type="button" class="chat-ch-pill ${activeChatChannel === 'general' ? 'active' : ''}" onclick="selectChatChannel('general')">
      🌐 Ümumi ${genMeta?.count ? `(${genMeta.count})` : ''}
      ${genUnread ? '<span class="chat-ch-dot"></span>' : ''}
    </button>
  `;

  (STATE.users || []).forEach(u => {
    if (u.id === CURRENT_USER.id) return;
    const ch = getDmChannelId(CURRENT_USER.id, u.id);
    const meta = chatChannelMetaCache[ch];
    const unread = meta && meta.last_id && seen[ch] !== meta.last_id && activeChatChannel !== ch;
    const shortName = escapeHtml(u.name.split(' ')[0]);
    html += `
      <button type="button" class="chat-ch-pill ${activeChatChannel === ch ? 'active' : ''}" onclick="selectChatChannel('${ch}')">
        <span>${renderUserAvatar(u.avatar, 16)}</span>
        <span>${shortName}</span>
        ${unread ? '<span class="chat-ch-dot"></span>' : ''}
      </button>
    `;
  });

  bar.innerHTML = html;
}

async function loadChatMessages(scrollToBottom = false) {
  const box = document.getElementById('chat-messages-box');
  if (!box || !CURRENT_USER) return;

  try {
    const res = await apiFetch(`/api/chat?channel=${encodeURIComponent(activeChatChannel)}&limit=80`);
    if (!res.ok) return;
    const data = await res.json();
    const msgs = data.messages || [];
    chatChannelMetaCache = data.channels_meta || {};

    const prevLastId = chatMessagesCache.length ? chatMessagesCache[chatMessagesCache.length - 1].id : '';
    const newLastId = msgs.length ? msgs[msgs.length - 1].id : '';
    const changed = msgs.length !== chatMessagesCache.length || prevLastId !== newLastId;
    chatMessagesCache = msgs;

    markChannelSeen(activeChatChannel, newLastId);
    renderChatChannelsBar();

    if (!changed && !scrollToBottom) return;

    if (msgs.length === 0) {
      box.innerHTML = `
        <div style="text-align:center; padding:36px 16px; color:var(--text-muted); font-size:13px;">
          <div style="font-size:28px; margin-bottom:6px;">💬</div>
          Hələlik mesaj yoxdur. İlk mesajı siz yazın!
        </div>
      `;
      return;
    }

    const isAdmin = CURRENT_USER.role === 'ADMIN';
    const wasNearBottom = (box.scrollHeight - box.scrollTop - box.clientHeight) < 80;

    box.innerHTML = msgs.map(m => {
      const isMine = m.sender_id === CURRENT_USER.id;
      const dt = new Date(m.created_at);
      const timeStr = isNaN(dt.getTime()) ? '' : dt.toLocaleTimeString('az-AZ', { hour: '2-digit', minute: '2-digit' });
      const dateStr = isNaN(dt.getTime()) ? '' : dt.toLocaleDateString('az-AZ', { day: 'numeric', month: 'short' });
      const canDel = isMine || isAdmin;

      const textHtml = m.message ? `<div class="chat-msg-text">${escapeHtml(m.message)}</div>` : '';
      const rawUrl = m.media_url || m.photo_url || '';
      const mUrl = rawUrl ? mediaUrl(rawUrl) : '';
      const mType = m.media_type || (m.photo_url ? 'image' : '');

      let mediaHtml = '';
      if (mUrl) {
        if (mType === 'video') {
          mediaHtml = `<video src="${escapeHtml(mUrl)}" class="chat-video-player" controls playsinline preload="metadata"></video>`;
        } else if (mType === 'voice') {
          const durTag = m.duration_sec ? `<span style="font-size:10px; opacity:0.8; margin-left:4px;">🎤 ${formatDuration(m.duration_sec)}</span>` : '';
          mediaHtml = `<div style="display:flex; align-items:center; gap:4px; margin-top:4px;"><audio src="${escapeHtml(mUrl)}" class="chat-audio-player" controls preload="metadata"></audio>${durTag}</div>`;
        } else if (mType === 'file') {
          const fName = escapeHtml(m.file_name || 'Sənəd');
          const fSize = m.file_size ? ` · ${formatBytes(m.file_size)}` : '';
          mediaHtml = `
            <a href="${escapeHtml(mUrl)}" download="${fName}" target="_blank" class="chat-doc-card">
              <span style="font-size:20px;">📄</span>
              <div style="min-width:0; flex:1;">
                <div style="font-size:12px; font-weight:800; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">${fName}</div>
                <div style="font-size:10px; opacity:0.8;">Yüklə${fSize}</div>
              </div>
              <span>⬇</span>
            </a>
          `;
        } else {
          mediaHtml = `<img src="${escapeHtml(mUrl)}" class="chat-photo-img" alt="şəkil" onclick="window.open('${escapeHtml(mUrl)}', '_blank')">`;
        }
      }

      const gearHtml = m.item_code
        ? `<div class="chat-gear-tag" onclick="openGearDetails('${escapeHtml(m.item_code)}')">📦 ${escapeHtml(m.item_name || m.item_code)} · <span style="font-family:monospace;">${escapeHtml(m.item_code)}</span></div>`
        : '';

      return `
        <div class="chat-msg-row ${isMine ? 'mine' : 'theirs'}">
          <div class="chat-msg-ava">${renderUserAvatar(m.sender_avatar, 30)}</div>
          <div class="chat-bubble">
            <div class="chat-msg-meta">
              <span>${escapeHtml(m.sender_name)}</span>
              <span>· ${escapeHtml(m.sender_role || '')}</span>
            </div>
            ${textHtml}
            ${mediaHtml}
            ${gearHtml}
            <div class="chat-msg-time">
              <span>${dateStr} ${timeStr}</span>
              ${canDel ? `<button type="button" class="chat-del-btn" onclick="deleteChatMessage('${m.id}')" title="Mesajı sil">🗑️</button>` : ''}
            </div>
          </div>
        </div>
      `;
    }).join('');

    if (scrollToBottom || wasNearBottom || prevLastId !== newLastId) {
      box.scrollTop = box.scrollHeight;
    }
    updateChatSendMicBtn();
  } catch (e) {
    console.warn('Chat fetch err:', e);
  }
}

function toggleChatAttachMenu() {
  const m = document.getElementById('chat-attach-menu');
  if (m) m.classList.toggle('hidden');
}

function closeChatAttachMenu() {
  document.getElementById('chat-attach-menu')?.classList.add('hidden');
}

function pickChatMedia(kind) {
  closeChatAttachMenu();
  const map = {
    photo: 'chat-photo-input',
    video: 'chat-video-input',
    audio: 'chat-audio-input',
    file: 'chat-file-input'
  };
  const el = document.getElementById(map[kind]);
  if (el) el.click();
}

function handleChatFileSelect(input, kind) {
  const file = input?.files && input.files[0];
  if (!file) return;
  if (file.size > 35 * 1024 * 1024) {
    showToast("Fayl ölçüsü 35 MB-dan kiçik olmalıdır", "warn");
    input.value = '';
    return;
  }
  pendingChatMediaFile = file;
  pendingChatMediaKind = kind;
  pendingChatMediaName = file.name || 'fayl';
  if (pendingChatMediaPreviewUrl) URL.revokeObjectURL(pendingChatMediaPreviewUrl);
  pendingChatMediaPreviewUrl = URL.createObjectURL(file);
  renderChatAttachPreview();
  updateChatSendMicBtn();
}

function updateChatSendMicBtn() {
  const inp = document.getElementById('chat-message-input');
  const voiceBtn = document.getElementById('chat-voice-btn');
  const sendBtn = document.getElementById('chat-send-btn');
  if (!voiceBtn || !sendBtn) return;
  const hasContent = Boolean((inp?.value || '').trim() || pendingChatMediaFile || pendingChatGear);
  voiceBtn.classList.toggle('hidden', hasContent);
  sendBtn.classList.toggle('hidden', !hasContent);
}

async function startVoiceRecording() {
  if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
    // Fallback to audio file picker if mic API unavailable
    pickChatMedia('audio');
    return;
  }
  closeChatAttachMenu();
  try {
    const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
    let mime = '';
    if (MediaRecorder.isTypeSupported('audio/webm;codecs=opus')) mime = 'audio/webm;codecs=opus';
    else if (MediaRecorder.isTypeSupported('audio/webm')) mime = 'audio/webm';
    else if (MediaRecorder.isTypeSupported('audio/mp4')) mime = 'audio/mp4';

    mediaRecorderRef = mime ? new MediaRecorder(stream, { mimeType: mime }) : new MediaRecorder(stream);
    voiceChunks = [];
    voiceRecSeconds = 0;

    mediaRecorderRef.ondataavailable = (ev) => {
      if (ev.data && ev.data.size > 0) voiceChunks.push(ev.data);
    };

    mediaRecorderRef.start();
    document.getElementById('chat-composer-row')?.classList.add('hidden');
    document.getElementById('chat-rec-bar')?.classList.remove('hidden');
    document.getElementById('chat-rec-timer').textContent = '0:00';

    voiceRecTimer = setInterval(() => {
      voiceRecSeconds++;
      const tEl = document.getElementById('chat-rec-timer');
      if (tEl) tEl.textContent = formatDuration(voiceRecSeconds);
    }, 1000);
  } catch (err) {
    showToast("Mikrofona icazə verilmədi — fayldan audio seçə bilərsiniz", "warn");
    pickChatMedia('audio');
  }
}

function stopRecorderTracks() {
  if (voiceRecTimer) {
    clearInterval(voiceRecTimer);
    voiceRecTimer = null;
  }
  document.getElementById('chat-rec-bar')?.classList.add('hidden');
  document.getElementById('chat-composer-row')?.classList.remove('hidden');
  if (mediaRecorderRef && mediaRecorderRef.stream) {
    mediaRecorderRef.stream.getTracks().forEach(t => t.stop());
  }
}

function cancelVoiceRecording() {
  if (mediaRecorderRef && mediaRecorderRef.state !== 'inactive') {
    mediaRecorderRef.onstop = null;
    mediaRecorderRef.stop();
  }
  stopRecorderTracks();
  voiceChunks = [];
  voiceRecSeconds = 0;
}

async function stopAndSendVoiceRecording() {
  if (!mediaRecorderRef || mediaRecorderRef.state === 'inactive') {
    cancelVoiceRecording();
    return;
  }
  const dur = Math.max(1, voiceRecSeconds);
  const rec = mediaRecorderRef;
  const mimeType = rec.mimeType || 'audio/webm';
  const ext = mimeType.includes('mp4') ? '.m4a' : (mimeType.includes('ogg') ? '.ogg' : '.webm');

  rec.onstop = async () => {
    stopRecorderTracks();
    const blob = new Blob(voiceChunks, { type: mimeType });
    voiceChunks = [];
    if (blob.size < 200) return;

    try {
      const fd = new FormData();
      fd.append('file', blob, `voice_${Date.now()}${ext}`);
      fd.append('kind_hint', 'voice');
      const upRes = await apiFetch('/api/upload-media', { method: 'POST', body: fd });
      const upData = await upRes.json();
      if (!upRes.ok) throw new Error(upData.detail || 'Səs yüklənmədi');

      const res = await apiFetch('/api/chat/send', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          channel: activeChatChannel,
          message: '',
          media_type: 'voice',
          media_url: upData.url,
          file_name: upData.file_name,
          file_size: upData.file_size,
          duration_sec: dur
        })
      });
      if (!res.ok) {
        const d = await res.json();
        throw new Error(d.detail || 'Səs göndərilmədi');
      }
      await loadChatMessages(true);
      await fetchAppState();
    } catch (err) {
      showToast('Xəta: ' + err.message, 'error');
    }
  };
  rec.stop();
}

function openChatGearPicker() {
  const inp = document.getElementById('chat-gear-search');
  if (inp) inp.value = '';
  renderChatGearPickerList();
  openSheet('sheet-chat-gear');
}

function renderChatGearPickerList() {
  const listEl = document.getElementById('chat-gear-picker-list');
  if (!listEl) return;
  const q = (document.getElementById('chat-gear-search')?.value || '').trim();
  let items = STATE.items || [];
  if (q) {
    items = items
      .map(i => ({ item: i, score: scorePrefixMatch(i, q) }))
      .filter(e => e.score > 0)
      .sort((a, b) => b.score - a.score)
      .map(e => e.item);
  }
  listEl.innerHTML = items.slice(0, 40).map(item => {
    const icon = CATEGORY_ICONS[item.category] || '📦';
    const holder = item.current_holder_id ? (STATE.users || []).find(u => u.id === item.current_holder_id) : null;
    const st = item.status === 'available' ? 'S1 Anbar' : (holder ? holder.name : 'İstifadədə');
    return `
      <div class="bulk-ret-row" onclick="attachChatGear('${escapeHtml(item.code)}')">
        <span style="font-size:20px;">${icon}</span>
        <div style="flex:1; min-width:0;">
          <div style="font-size:13px; font-weight:800;">${escapeHtml(item.name)} #${String(item.unit_number).padStart(2, '0')}</div>
          <div style="font-size:11px; color:var(--text-muted);">${escapeHtml(item.code)} · ${escapeHtml(st)}</div>
        </div>
        <span style="color:var(--orange); font-weight:800; font-size:12px;">Seç</span>
      </div>
    `;
  }).join('');
}

function attachChatGear(code) {
  const item = (STATE.items || []).find(i => i.code === code);
  if (!item) return;
  pendingChatGear = {
    code: item.code,
    name: `${item.name} #${String(item.unit_number).padStart(2, '0')}`
  };
  closeAllSheets();
  renderChatAttachPreview();
  updateChatSendMicBtn();
  document.getElementById('chat-message-input')?.focus();
}

function clearChatAttachments() {
  pendingChatMediaFile = null;
  pendingChatMediaKind = null;
  pendingChatMediaName = '';
  if (pendingChatMediaPreviewUrl) {
    URL.revokeObjectURL(pendingChatMediaPreviewUrl);
    pendingChatMediaPreviewUrl = null;
  }
  pendingChatGear = null;
  ['chat-photo-input', 'chat-video-input', 'chat-audio-input', 'chat-file-input'].forEach(id => {
    const el = document.getElementById(id);
    if (el) el.value = '';
  });
  renderChatAttachPreview();
  updateChatSendMicBtn();
}

function renderChatAttachPreview() {
  const el = document.getElementById('chat-attach-preview');
  if (!el) return;
  if (!pendingChatMediaFile && !pendingChatGear) {
    el.classList.add('hidden');
    el.innerHTML = '';
    return;
  }
  let parts = [];
  if (pendingChatMediaFile) {
    if (pendingChatMediaKind === 'image' && pendingChatMediaPreviewUrl) {
      parts.push(`<img src="${pendingChatMediaPreviewUrl}" style="width:36px; height:36px; border-radius:8px; object-fit:cover;"> <span>📷 Şəkil hazır</span>`);
    } else if (pendingChatMediaKind === 'video') {
      parts.push(`<span>🎥 ${escapeHtml(pendingChatMediaName)} (${formatBytes(pendingChatMediaFile.size)})</span>`);
    } else if (pendingChatMediaKind === 'voice') {
      parts.push(`<span>🎵 ${escapeHtml(pendingChatMediaName)}</span>`);
    } else {
      parts.push(`<span>📄 ${escapeHtml(pendingChatMediaName)} (${formatBytes(pendingChatMediaFile.size)})</span>`);
    }
  }
  if (pendingChatGear) {
    parts.push(`<span>📦 ${escapeHtml(pendingChatGear.name)} (${escapeHtml(pendingChatGear.code)})</span>`);
  }
  el.classList.remove('hidden');
  el.innerHTML = `
    <div style="display:flex; align-items:center; gap:8px; flex:1; flex-wrap:wrap;">${parts.join(' · ')}</div>
    <button type="button" class="btn-upload-avatar" style="padding:3px 8px; font-size:11px;" onclick="clearChatAttachments()">✕ Ləğv et</button>
  `;
}

async function sendChatMessage() {
  if (!CURRENT_USER) return;
  const input = document.getElementById('chat-message-input');
  const sendBtn = document.getElementById('chat-send-btn');
  const text = (input?.value || '').trim();

  if (!text && !pendingChatMediaFile && !pendingChatGear) {
    showToast("Mesaj yazın və ya fayl/media seçin", "warn");
    return;
  }

  if (sendBtn) sendBtn.disabled = true;
  try {
    let mediaUrl = null;
    let mediaType = null;
    let fileName = null;
    let fileSize = 0;

    if (pendingChatMediaFile) {
      let uploadBlob = pendingChatMediaFile;
      let uploadName = pendingChatMediaName || 'file.bin';
      if (pendingChatMediaKind === 'image') {
        uploadBlob = await compressImageFile(pendingChatMediaFile);
        uploadName = pendingChatMediaName || 'chat_photo.jpg';
      }
      const fd = new FormData();
      fd.append('file', uploadBlob, uploadName);
      if (pendingChatMediaKind) fd.append('kind_hint', pendingChatMediaKind);

      const upRes = await apiFetch('/api/upload-media', { method: 'POST', body: fd });
      const upData = await upRes.json();
      if (!upRes.ok) throw new Error(upData.detail || 'Fayl yüklənmədi');
      mediaUrl = upData.url;
      mediaType = upData.media_type;
      fileName = upData.file_name;
      fileSize = upData.file_size || 0;
    }

    const res = await apiFetch('/api/chat/send', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        channel: activeChatChannel,
        message: text,
        photo_url: mediaType === 'image' ? mediaUrl : null,
        media_type: mediaType,
        media_url: mediaUrl,
        file_name: fileName,
        file_size: fileSize,
        item_code: pendingChatGear ? pendingChatGear.code : null,
        item_name: pendingChatGear ? pendingChatGear.name : null
      })
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Mesaj göndərilmədi');

    if (input) input.value = '';
    clearChatAttachments();
    await loadChatMessages(true);
    await fetchAppState();
  } catch (err) {
    showToast("Xəta: " + err.message, "error");
  } finally {
    if (sendBtn) sendBtn.disabled = false;
  }
}

async function deleteChatMessage(msgId) {
  if (!window.confirm("Bu mesajı silmək istədiyinizə əminsiniz?")) return;
  try {
    const res = await apiFetch(`/api/chat/delete/${encodeURIComponent(msgId)}`, { method: 'POST' });
    const data = await res.json();
    if (!res.ok) throw new Error(data.detail || 'Silmək olmadı');
    await loadChatMessages(false);
    await fetchAppState();
  } catch (err) {
    showToast("Xəta: " + err.message, "error");
  }
}
