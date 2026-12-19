// Runs inside an AI Disco YouTube window (#183), injected by the desktop
// shell before the page's own scripts. It taps the sound of the page's
// <video> element with Web Audio and sends short blocks of samples to the
// engine, only to be analysed (beats, waveform): nothing is stored as audio.
// The shell calls window.__aiDisco.apply(target) a few times per second to
// set play state, position, volume and speed.
//
// `__AI_DISCO_YT__` is replaced by the shell with { mode, videoId }.
(() => {
  if (window.top !== window || window.__aiDisco) return;
  const CFG = __AI_DISCO_YT__;
  const BLOCK_SECS = 0.25; // wall time per block sent
  const SEEK_TOLERANCE = 0.35; // seconds of drift before a live seek

  const invoke = (cmd, args) => {
    const ipc = window.__TAURI_INTERNALS__;
    if (!ipc) return;
    ipc.invoke(cmd, args).catch(() => {});
  };

  let target = { playing: false, at: null, volume: 0, speed: 1 };
  let video = null;
  let ctx = null;
  let out = null; // gain to the speakers (live volume, 0 ahead of time)
  let queue = [];
  let queued = 0;
  let queueT = null;
  let queueRate = 0;
  let queueSpeed = 1;
  let nextT = null;
  let lastState = '';
  let lastReport = 0;

  const currentId = () => {
    try {
      return new URL(location.href).searchParams.get('v');
    } catch {
      return null;
    }
  };
  const rightVideo = () => currentId() === CFG.videoId;
  const isAd = () => {
    const p = document.querySelector('.html5-video-player');
    return !!(p && p.classList.contains('ad-showing'));
  };
  const skipAd = () => {
    const b = document.querySelector(
      '.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern',
    );
    if (b) b.click();
  };
  const title = () => {
    const t = (document.title || '').replace(/^\(\d+\)\s*/, '').replace(/\s*-\s*YouTube$/, '');
    return t && t !== 'YouTube' ? t : null;
  };

  function report(state, detail) {
    const now = Date.now();
    // State changes at once, the same state every few seconds (length,
    // title), so the engine learns the song's details.
    if (state === lastState && now - lastReport < 3000) return;
    lastState = state;
    lastReport = now;
    const d = video && isFinite(video.duration) && !isAd() && rightVideo() ? video.duration : null;
    invoke('plugin:ytap|report', {
      report: {
        videoId: CFG.videoId,
        mode: CFG.mode,
        state,
        duration: d,
        title: rightVideo() ? title() : null,
        detail: detail || null,
      },
    });
  }

  function toBase64(int16) {
    const bytes = new Uint8Array(int16.buffer, int16.byteOffset, int16.byteLength);
    let bin = '';
    for (let i = 0; i < bytes.length; i += 0x8000) {
      bin += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000));
    }
    return btoa(bin);
  }

  function flush() {
    if (!queued || queueT === null) return;
    const all = new Int16Array(queued);
    let o = 0;
    for (const q of queue) {
      all.set(q, o);
      o += q.length;
    }
    invoke('plugin:ytap|chunk', {
      chunk: {
        videoId: CFG.videoId,
        mode: CFG.mode,
        t: queueT,
        rate: queueRate,
        speed: queueSpeed,
        pcm: toBase64(all),
      },
    });
    queue = [];
    queued = 0;
    queueT = null;
  }

  function onAudio(e) {
    if (!video || video.paused || isAd() || !rightVideo()) {
      flush();
      nextT = null;
      return;
    }
    const speed = video.playbackRate || 1;
    const buf = e.inputBuffer;
    const l = buf.getChannelData(0);
    const r = buf.numberOfChannels > 1 ? buf.getChannelData(1) : l;
    // Mono at half the context rate.
    const n = l.length >> 1;
    const pcm = new Int16Array(n);
    for (let i = 0; i < n; i++) {
      const v = (l[2 * i] + l[2 * i + 1] + r[2 * i] + r[2 * i + 1]) / 4;
      pcm[i] = Math.max(-1, Math.min(1, v)) * 32767;
    }
    // preservesPitch is off, so at speed s the samples are the song
    // resampled: s * rate / 2 samples per second of video time.
    const rate = (ctx.sampleRate / 2) * speed;
    const secs = n / rate;
    const est = Math.max(0, video.currentTime - secs);
    if (nextT === null || Math.abs(est - nextT) > 0.3 || speed !== queueSpeed) {
      flush();
      nextT = est;
    }
    if (queueT === null) {
      queueT = nextT;
      queueRate = rate;
      queueSpeed = speed;
    }
    queue.push(pcm);
    queued += n;
    nextT += secs;
    if (queued / rate >= BLOCK_SECS * speed) flush();
  }

  function hook(v) {
    video = v;
    nextT = null;
    try {
      ctx = ctx || new AudioContext();
      const src = ctx.createMediaElementSource(v);
      out = ctx.createGain();
      out.gain.value = 0;
      src.connect(out);
      out.connect(ctx.destination);
      // The tap must be pulled by the graph, so it feeds a silent gain.
      const tap = ctx.createScriptProcessor(4096, 2, 1);
      const sink = ctx.createGain();
      sink.gain.value = 0;
      src.connect(tap);
      tap.connect(sink);
      sink.connect(ctx.destination);
      tap.onaudioprocess = onAudio;
    } catch (err) {
      report('error', String(err));
    }
  }

  function tick() {
    if (/^consent\./.test(location.hostname)) {
      report('consent');
      return;
    }
    const v = document.querySelector('video.html5-main-video') || document.querySelector('video');
    if (!v) return;
    if (v !== video) hook(v);
    if (ctx && ctx.state === 'suspended') ctx.resume().catch(() => {});
    v.preservesPitch = false;
    v.webkitPreservesPitch = false;
    v.muted = false;
    v.volume = 1;
    if (!rightVideo()) {
      // YouTube moved on to another video (autoplay): never tap it.
      if (out) out.gain.value = 0;
      if (!v.paused) v.pause();
      report('ended');
      return;
    }
    if (isAd()) {
      // Ads run silently and are skipped when possible.
      if (out) out.gain.value = 0;
      skipAd();
      if (v.paused) v.play().catch(() => {});
      report('ad');
      return;
    }
    if (out) out.gain.value = CFG.mode === 'live' ? Math.max(0, Math.min(1, target.volume)) : 0;
    const speed = target.speed || 1;
    if (Math.abs(v.playbackRate - speed) > 1e-3) v.playbackRate = speed;
    if (target.playing) {
      if (target.at !== null && Math.abs(v.currentTime - target.at) > SEEK_TOLERANCE * speed) {
        v.currentTime = target.at;
      }
      if (v.paused && !v.ended) {
        v.play().catch(() => report('blocked'));
      }
    } else {
      if (!v.paused) v.pause();
      if (target.at !== null && Math.abs(v.currentTime - target.at) > 0.05) {
        v.currentTime = target.at;
      }
    }
    if (ctx && ctx.state === 'suspended' && target.playing) {
      report('blocked');
    } else if (v.ended) {
      flush();
      report('ended');
    } else {
      report(v.paused ? 'paused' : 'playing');
    }
  }

  window.__aiDisco = {
    apply(t) {
      target = Object.assign(target, t);
      tick();
    },
  };
  setInterval(tick, 250);
})();
