(function () {
  let deferredInstallPrompt = null;
  let mediaRecorderRef = null;
  let voiceChunks = [];
  let voiceMime = 'audio/webm';

  if ('serviceWorker' in navigator && !window.Capacitor) {
    window.addEventListener('load', () => {
      navigator.serviceWorker.register('/sw.js', { updateViaCache: 'none' }).then((reg) => {
        reg.update().catch(() => {});
      }).catch(() => {});
    });
  }

  window.addEventListener('beforeinstallprompt', (e) => {
    e.preventDefault();
    deferredInstallPrompt = e;
    window.dispatchEvent(new CustomEvent('tc-install-available'));
  });

  window.tcHasInstallPrompt = function () {
    return Boolean(deferredInstallPrompt);
  };

  window.tcTriggerPwaInstall = async function () {
    if (!deferredInstallPrompt) return false;
    deferredInstallPrompt.prompt();
    const res = await deferredInstallPrompt.userChoice;
    deferredInstallPrompt = null;
    return Boolean(res && res.outcome === 'accepted');
  };

  window.tcGetApiBase = function () {
    return String(window.TC_API_BASE || '').replace(/\/$/, '');
  };

  window.tcGetAssetPrefix = function () {
    return String(window.TC_ASSET_PREFIX || '/static/');
  };

  window.tcGetApkVersion = function () {
    return String(window.TC_APK_VERSION || '');
  };

  window.tcIsCapacitor = function () {
    return Boolean(window.Capacitor);
  };

  window.tcIsStandalone = function () {
    return Boolean(
      window.Capacitor ||
      (window.matchMedia && window.matchMedia('(display-mode: standalone)').matches) ||
      window.navigator.standalone === true ||
      (document.referrer && document.referrer.includes('android-app://'))
    );
  };

  window.tcGetTheme = function () {
    return localStorage.getItem('tc_theme_v10') || 'light';
  };

  window.tcApplyTheme = function (theme) {
    const t = theme === 'dark' ? 'dark' : 'light';
    document.body.setAttribute('data-theme', t);
    localStorage.setItem('tc_theme_v10', t);
    const meta = document.querySelector('meta[name="theme-color"]');
    if (meta) meta.setAttribute('content', t === 'light' ? '#F6F8FC' : '#090B10');
  };

  window.tcVibrate = function (ms) {
    if (navigator.vibrate) navigator.vibrate(ms);
  };

  window.tcConfirm = function (msg) {
    return window.confirm(msg);
  };

  window.tcOpenUrl = function (url) {
    if (!url) return;
    try {
      if (window.Capacitor) {
        const opened = window.open(url, '_system');
        if (opened) return;
      }
      const a = document.createElement('a');
      a.href = url;
      a.target = '_blank';
      a.rel = 'noopener';
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
    } catch (_e) {
      window.location.href = url;
    }
  };

  // Swipe-down gesture to close bottom sheets cleanly on mobile (.sheet-panel)
  (function initSheetSwipeClose() {
    let startY = null;
    let activeOverlay = null;
    let activePanel = null;
    let startedOnHandle = false;

    document.addEventListener('touchstart', (e) => {
      const overlay = e.target.closest && e.target.closest('.sheet-overlay.active');
      if (!overlay) return;
      const panel = overlay.querySelector('.sheet-panel, .sheet-card, .sheet-content, .sheet');
      if (!panel) return;
      startedOnHandle = Boolean(e.target.closest && e.target.closest('.sheet-drag-handle'));
      if (!startedOnHandle && panel.scrollTop > 4) return;
      if (!e.touches || !e.touches[0]) return;
      startY = e.touches[0].clientY;
      activeOverlay = overlay;
      activePanel = panel;
    }, { passive: true });

    document.addEventListener('touchmove', (e) => {
      if (startY === null || !activePanel || !e.touches || !e.touches[0]) return;
      const dy = e.touches[0].clientY - startY;
      if (dy > 0 && (startedOnHandle || activePanel.scrollTop <= 4)) {
        activePanel.style.transition = 'none';
        activePanel.style.transform = `translateY(${Math.min(dy * 0.75, 220)}px)`;
      }
    }, { passive: true });

    document.addEventListener('touchend', (e) => {
      if (startY === null || !activeOverlay || !activePanel) return;
      const endY = (e.changedTouches && e.changedTouches[0]) ? e.changedTouches[0].clientY : startY;
      const dy = endY - startY;
      activePanel.style.transition = '';
      activePanel.style.transform = '';
      if (dy > 45 && (startedOnHandle || activePanel.scrollTop <= 4)) {
        activeOverlay.click();
      }
      startY = null;
      activeOverlay = null;
      activePanel = null;
      startedOnHandle = false;
    }, { passive: true });

    // Also close sheet on wheel scroll directly on the dark overlay backdrop
    document.addEventListener('wheel', (e) => {
      if (e.target && e.target.classList && e.target.classList.contains('sheet-overlay') && e.target.classList.contains('active')) {
        e.target.click();
      }
    }, { passive: true });
  })();

  window.tcClickById = function (id) {
    const el = document.getElementById(id);
    if (el) el.click();
  };

  window.tcClearInputById = function (id) {
    const el = document.getElementById(id);
    if (el) el.value = '';
  };

  window.tcScrollTop = function () {
    window.scrollTo({ top: 0, behavior: 'smooth' });
  };

  window.tcScrollToBottom = function (id) {
    const el = document.getElementById(id);
    if (el) el.scrollTop = el.scrollHeight;
  };

  window.tcCreateObjectUrl = function (blob) {
    return URL.createObjectURL(blob);
  };

  window.tcRevokeObjectUrl = function (url) {
    if (url) URL.revokeObjectURL(url);
  };

  window.tcCompressImage = function (file, maxDim) {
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
            h = Math.round((h * maxDim) / w);
            w = maxDim;
          } else if (h > maxDim) {
            w = Math.round((w * maxDim) / h);
            h = maxDim;
          }
          const canvas = document.createElement('canvas');
          canvas.width = w;
          canvas.height = h;
          const ctx = canvas.getContext('2d');
          ctx.drawImage(img, 0, 0, w, h);
          canvas.toBlob((blob) => resolve(blob || file), 'image/jpeg', 0.84);
        };
        img.onerror = () => resolve(file);
        img.src = ev.target.result;
      };
      reader.onerror = () => resolve(file);
      reader.readAsDataURL(file);
    });
  };

  window.tcStartVoiceRec = async function () {
    if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
      return 'UNAVAILABLE';
    }
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      let mime = '';
      if (window.MediaRecorder && MediaRecorder.isTypeSupported('audio/webm;codecs=opus')) {
        mime = 'audio/webm;codecs=opus';
      } else if (window.MediaRecorder && MediaRecorder.isTypeSupported('audio/webm')) {
        mime = 'audio/webm';
      } else if (window.MediaRecorder && MediaRecorder.isTypeSupported('audio/mp4')) {
        mime = 'audio/mp4';
      }
      mediaRecorderRef = mime ? new MediaRecorder(stream, { mimeType: mime }) : new MediaRecorder(stream);
      voiceMime = mediaRecorderRef.mimeType || mime || 'audio/webm';
      voiceChunks = [];
      mediaRecorderRef.ondataavailable = (ev) => {
        if (ev.data && ev.data.size > 0) voiceChunks.push(ev.data);
      };
      mediaRecorderRef.start();
      return 'OK';
    } catch (e) {
      return 'DENIED';
    }
  };

  window.tcStopVoiceRec = function () {
    return new Promise((resolve) => {
      if (!mediaRecorderRef || mediaRecorderRef.state === 'inactive') {
        resolve(null);
        return;
      }
      const rec = mediaRecorderRef;
      rec.onstop = () => {
        if (rec.stream) rec.stream.getTracks().forEach((t) => t.stop());
        const blob = new Blob(voiceChunks, { type: voiceMime });
        voiceChunks = [];
        mediaRecorderRef = null;
        resolve(blob);
      };
      rec.stop();
    });
  };

  window.tcCancelVoiceRec = function () {
    if (mediaRecorderRef && mediaRecorderRef.state !== 'inactive') {
      const rec = mediaRecorderRef;
      rec.onstop = () => {
        if (rec.stream) rec.stream.getTracks().forEach((t) => t.stop());
      };
      rec.stop();
    }
    mediaRecorderRef = null;
    voiceChunks = [];
  };

  window.tcGetVoiceExt = function () {
    if (voiceMime.includes('mp4')) return '.m4a';
    if (voiceMime.includes('ogg')) return '.ogg';
    return '.webm';
  };

  window.tcFormatTimeAz = function (isoStr) {
    if (!isoStr) return 'Yeni';
    const dt = new Date(isoStr);
    if (isNaN(dt.getTime())) return 'Yeni';
    return dt.toLocaleTimeString('az-AZ', { hour: '2-digit', minute: '2-digit' });
  };

  window.tcFormatDateAz = function (isoStr) {
    if (!isoStr) return '';
    const dt = new Date(isoStr);
    if (isNaN(dt.getTime())) return '';
    return dt.toLocaleDateString('az-AZ', { day: 'numeric', month: 'short', year: 'numeric' });
  };

  window.tcFormatShortDateTimeAz = function (isoStr) {
    if (!isoStr) return '';
    const dt = new Date(isoStr);
    if (isNaN(dt.getTime())) return '';
    return dt.toLocaleString('az-AZ', { dateStyle: 'short', timeStyle: 'short' });
  };

  window.tcTriggerConfetti = function () {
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
        life: 1,
      });
    }
    function frame() {
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      let active = false;
      particles.forEach((p) => {
        if (p.life <= 0) return;
        active = true;
        p.x += p.vx;
        p.y += p.vy;
        p.vy += 0.35;
        p.rotation += p.rv;
        p.life -= 0.016;
        ctx.save();
        ctx.translate(p.x, p.y);
        ctx.rotate((p.rotation * Math.PI) / 180);
        ctx.fillStyle = p.color;
        ctx.globalAlpha = Math.max(0, p.life);
        ctx.fillRect(-p.size / 2, -p.size / 2, p.size, p.size * 0.6);
        ctx.restore();
      });
      if (active) requestAnimationFrame(frame);
      else ctx.clearRect(0, 0, canvas.width, canvas.height);
    }
    frame();
  };
})();
