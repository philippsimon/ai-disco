// Runs inside an AI Disco YouTube window (#183), injected by the desktop
// shell before the page's own scripts. It taps the sound of the page's
// <video> element with Web Audio and sends short blocks of samples to the
// engine, only to be analysed (beats, waveform): nothing is stored as audio.
// The shell calls window.__aiDisco.apply(target) a few times per second to
// set play state, position, volume and speed. It also reads the video's
// subtitles once (#221): they become the song's lyrics when LRCLIB has none.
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
  let tone = null; // the deck's EQ and filter (#253): low, mid, high, filter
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

  // ------------------------------------------------------------ subtitles

  let captionsSent = false;
  let captionTries = 0;

  // Captions from YouTube's json3 or srv3/XML timed text.
  function parseTimedText(text) {
    const out = [];
    const t = (text || '').trim();
    if (t.startsWith('{')) {
      const j = JSON.parse(t);
      for (const e of j.events || []) {
        if (!e.segs) continue;
        const line = e.segs.map((x) => x.utf8 || '').join('').replace(/\s+/g, ' ').trim();
        if (line) out.push({ t: (e.tStartMs || 0) / 1000, d: (e.dDurationMs || 0) / 1000, text: line });
      }
    } else if (t.startsWith('<')) {
      const doc = new DOMParser().parseFromString(t, 'text/xml');
      for (const n of doc.querySelectorAll('p, text')) {
        const ms = n.hasAttribute('t');
        const start = parseFloat(n.getAttribute(ms ? 't' : 'start') || '0');
        const dur = parseFloat(n.getAttribute(ms ? 'd' : 'dur') || '0');
        const line = (n.textContent || '').replace(/\s+/g, ' ').trim();
        if (line) out.push({ t: ms ? start / 1000 : start, d: ms ? dur / 1000 : dur, text: line });
      }
    }
    return out;
  }

  function sendCaptions(lines, track) {
    if (captionsSent || !lines.length) return;
    captionsSent = true;
    invoke('plugin:ytap|captions', {
      captions: {
        videoId: CFG.videoId,
        lang: (track && track.languageCode) || null,
        auto: !!(track && track.kind === 'asr'),
        lines,
      },
    });
  }

  function captionTrack() {
    const p = document.querySelector('#movie_player');
    const pr = (p && p.getPlayerResponse && p.getPlayerResponse()) || window.ytInitialPlayerResponse;
    if (!pr || !pr.videoDetails || pr.videoDetails.videoId !== CFG.videoId) return undefined;
    const r = pr.captions && pr.captions.playerCaptionsTracklistRenderer;
    const tracks = (r && r.captionTracks) || [];
    // Uploaded subtitles first, YouTube's generated ones else.
    return tracks.find((x) => x.kind !== 'asr') || tracks[0] || null;
  }

  // The page's own subtitle requests (newer pages need a token that only the
  // player adds): their answers are read as they arrive.
  const isTimedText = (url) => /\/api\/timedtext/.test(String(url || ''));
  const origFetch = window.fetch;
  window.fetch = function (input, init) {
    const res = origFetch.apply(this, arguments);
    const url = typeof input === 'string' ? input : input && input.url;
    if (!captionsSent && isTimedText(url)) {
      res
        .then((r) => r.clone().text())
        .then((text) => sendCaptions(parseTimedText(text), captionTrack()))
        .catch(() => {});
    }
    return res;
  };
  const origOpen = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function (method, url) {
    if (isTimedText(url)) {
      this.addEventListener('load', () => {
        try {
          sendCaptions(parseTimedText(this.responseText), captionTrack());
        } catch {
          /* not readable */
        }
      });
    }
    return origOpen.apply(this, arguments);
  };

  let captionAt = 0;
  async function readCaptions() {
    if (captionsSent || captionTries >= 3 || !rightVideo() || isAd()) return;
    // One try every few seconds (the player's own request needs time).
    if (Date.now() - captionAt < 5000) return;
    const track = captionTrack();
    if (track === undefined) return; // page not ready yet
    captionAt = Date.now();
    captionTries++;
    if (!track) {
      captionTries = 3; // the video has no subtitles
      return;
    }
    try {
      const r = await origFetch(track.baseUrl + '&fmt=json3', { credentials: 'include' });
      const lines = parseTimedText(await r.text());
      if (lines.length) return sendCaptions(lines, track);
    } catch {
      /* fall through to the player's own request */
    }
    // Let the player load the subtitles itself, then hide them again.
    const p = document.querySelector('#movie_player');
    try {
      p.loadModule('captions');
      p.setOption('captions', 'track', { languageCode: track.languageCode });
      setTimeout(() => {
        try {
          if (captionsSent) p.unloadModule('captions');
        } catch {
          /* old player */
        }
      }, 4000);
    } catch {
      /* no player API */
    }
  }

  // Signed in to YouTube (#223): the page's own config says so.
  function signedIn() {
    try {
      const v = window.ytcfg && window.ytcfg.get && window.ytcfg.get('LOGGED_IN');
      return typeof v === 'boolean' ? v : null;
    } catch {
      return null;
    }
  }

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
        signedIn: signedIn(),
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
      // The deck's EQ and filter sit between the video and the speakers;
      // the tap below reads the untouched sound for the analysis.
      const low = ctx.createBiquadFilter();
      low.type = 'lowshelf';
      const mid = ctx.createBiquadFilter();
      mid.type = 'peaking';
      mid.Q.value = 0.7;
      const high = ctx.createBiquadFilter();
      high.type = 'highshelf';
      const filter = ctx.createBiquadFilter();
      filter.type = 'allpass';
      tone = { low, mid, high, filter };
      src.connect(low);
      low.connect(mid);
      mid.connect(high);
      high.connect(filter);
      filter.connect(out);
      out.connect(ctx.destination);
      applyTone();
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

  // Glides to the new values so a turned knob never clicks.
  function setParam(p, v) {
    if (!ctx || !Number.isFinite(v)) return;
    p.setTargetAtTime(v, ctx.currentTime, 0.015);
  }

  function applyTone() {
    const t = target.tone;
    if (!tone || !t) return;
    setParam(tone.low.frequency, t.lowHz);
    setParam(tone.low.gain, t.lowDb);
    setParam(tone.mid.frequency, t.midHz);
    setParam(tone.mid.gain, t.midDb);
    setParam(tone.high.frequency, t.highHz);
    setParam(tone.high.gain, t.highDb);
    const type = t.filter === 'lowpass' || t.filter === 'highpass' ? t.filter : 'allpass';
    if (tone.filter.type !== type) tone.filter.type = type;
    setParam(tone.filter.frequency, type === 'allpass' ? 1000 : t.filterHz);
    setParam(tone.filter.Q, t.filterQ);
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
    if (!v.paused) readCaptions();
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
      applyTone();
      tick();
    },
  };
  setInterval(tick, 250);
})();
