// Entra antes de tudo na pagina e faz as vezes do Wallpaper Engine: opcoes, som, musica, pausa e ritmo.
(() => {
  'use strict';
  const topo = window.top === window;
  let E;
  try { E = window.top.__gustavo; } catch { }
  const I = /*INICIO*/{ props: {}, fps: 60, cada: 1, vol: 0.5, pausado: false }/*FIM*/;
  if (!E) E = { cada: I.cada, vol: I.vol, pausado: I.pausado, muda: new Set(), som: new Set(), midia: {}, ult: {}, fps: I.fps, props: I.props };
  if (topo) Object.defineProperty(window, '__gustavo', { value: E });
  const fala = o => { try { chrome.webview.postMessage(o); } catch { } };
  const tenta = (f, ...a) => { try { return f(...a); } catch (e) { console.error(e); } };

  // ritmo e pausa: parada, a pagina guarda os quadros e os relogios dela
  const raf = window.requestAnimationFrame.bind(window), agora = performance.now.bind(performance);
  const ST = window.setTimeout.bind(window), SI = window.setInterval.bind(window), CT = window.clearTimeout.bind(window);
  let fila = new Map(), prox = 1, n = 0, pedido = false, atraso = 0, parou = E.pausado ? agora() : 0;
  const hora = () => (parou || agora()) - atraso;
  performance.now = hora;
  const anda = () => {
    pedido = false;
    if (E.pausado) return;
    if (++n % E.cada) return pede();
    const f = fila, t = hora();
    fila = new Map();
    for (const [k, c] of f) { atual = f; if (f.has(k)) tenta(c, t); }
    atual = null;
    if (fila.size) pede();
  };
  let atual = null;
  const pede = () => { if (!pedido && !E.pausado) { pedido = true; raf(anda); } };
  window.requestAnimationFrame = c => { if (typeof c !== 'function') throw new TypeError('callback'); fila.set(++prox, c); pede(); return prox; };
  window.cancelAnimationFrame = k => { fila.delete(k); atual?.delete(k); };
  let presos = new Map();
  const roda = (c, a) => typeof c === 'function' ? c.apply(window, a) : (0, eval)(String(c));
  window.setTimeout = (c, ms, ...a) => { const id = ST(() => { if (E.pausado) presos.set(id, () => roda(c, a)); else roda(c, a); }, ms); return id; };
  window.setInterval = (c, ms, ...a) => SI(() => { if (!E.pausado) roda(c, a); }, ms);
  window.clearTimeout = window.clearInterval = id => { presos.delete(id); CT(id); };

  // volume: o que a pagina pede vezes o volume escolhido no app
  const M = HTMLMediaElement.prototype, dv = Object.getOwnPropertyDescriptor(M, 'volume'), quero = new WeakMap(), medias = new Set();
  const poeVol = m => dv.set.call(m, Math.min(1, Math.max(0, (quero.get(m) ?? 1) * E.vol)));
  Object.defineProperty(M, 'volume', { configurable: true, enumerable: true, get() { return quero.get(this) ?? 1; }, set(v) { v = +v; if (!(v >= 0 && v <= 1)) return dv.set.call(this, v); quero.set(this, v); poeVol(this); } });
  const play = M.play;
  M.play = function () { medias.add(this); poeVol(this); if (E.pausado) { retomar.add(this); return Promise.resolve(); } return play.call(this); };
  const retomar = new Set(), ctxs = new Map();
  document.addEventListener('play', e => { if (e.target instanceof HTMLMediaElement) { medias.add(e.target); poeVol(e.target); } }, true);
  if (window.AudioNode) {
    const liga = AudioNode.prototype.connect, solta = AudioNode.prototype.disconnect;
    const saida = c => { let g = ctxs.get(c); if (!g) { g = c.createGain(); g.gain.value = E.vol; liga.call(g, c.destination); ctxs.set(c, g); if (E.pausado) c.suspend(); } return g; };
    const e = (o, d) => d instanceof AudioDestinationNode && o.context instanceof AudioContext;
    AudioNode.prototype.connect = function (d, ...a) { if (e(this, d)) { liga.call(this, saida(this.context), a[0] ?? 0); return d; } return liga.call(this, d, ...a); };
    AudioNode.prototype.disconnect = function (d, ...a) { return e(this, d) ? solta.call(this, saida(this.context), ...a) : d === undefined ? solta.call(this) : solta.call(this, d, ...a); };
  }
  let anims = [];
  const pausa = p => {
    if (p) {
      if (!parou) parou = agora();
      for (const m of [...medias, ...document.querySelectorAll('video,audio')]) if (!m.paused) { retomar.add(m); m.pause(); }
      for (const [c] of ctxs) if (c.state === 'running') tenta(() => c.suspend());
      anims = document.getAnimations?.().filter(a => a.playState === 'running') ?? [];
      anims.forEach(a => tenta(() => a.pause()));
    } else {
      if (parou) { atraso += agora() - parou; parou = 0; }
      for (const m of retomar) play.call(m).catch(() => { });
      retomar.clear();
      for (const [c] of ctxs) tenta(() => c.resume());
      anims.forEach(a => tenta(() => a.play())); anims = [];
      const q = presos; presos = new Map(); for (const f of q.values()) tenta(f);
      if (fila.size) pede();
    }
    tenta(() => ouvinte()?.setPaused?.(p));
  };
  const vol = () => { document.querySelectorAll('video,audio').forEach(m => medias.add(m)); medias.forEach(poeVol); for (const g of ctxs.values()) g.gain.value = E.vol; };
  E.muda.add((k, v) => k === 'pausado' ? pausa(v) : k === 'vol' ? vol() : k === 'cada' ? 0 : k === 'props' ? entrega(v) : 0);

  // opcoes do papel
  const ouvinte = () => window.wallpaperPropertyListener;
  let dado = null;
  const entrega = novas => { const o = ouvinte(); if (!o) return; if (dado !== o) { dado = o; novas = E.props; if (o.applyGeneralProperties) tenta(() => o.applyGeneralProperties({ fps: E.fps })); } if (o.applyUserProperties && Object.keys(novas).length) tenta(() => o.applyUserProperties(structuredClone(novas))); };
  const vigia = () => { let k = 0; const f = () => { if (ouvinte() && dado !== ouvinte()) entrega(E.props); if (++k < 120) ST(f, k < 20 ? 100 : 1000); }; f(); };
  if (document.readyState === 'complete') vigia(); else window.addEventListener('load', vigia);
  if (E.pausado) ST(() => pausa(true), 0);

  // som do PC, musica e arquivos
  const def = (k, v) => Object.defineProperty(window, k, { value: v, writable: true, configurable: true });
  def('wallpaperRegisterAudioListener', f => { if (typeof f === 'function') { E.som.add(f); fala({ som: 1 }); } });
  def('wallpaperMediaIntegration', { PLAYBACK_STOPPED: 0, PLAYBACK_PLAYING: 1, PLAYBACK_PAUSED: 2, playback: { STOPPED: 0, PLAYING: 1, PAUSED: 2 } });
  for (const k of ['Status', 'Properties', 'Thumbnail', 'Playback', 'Timeline']) def(`wallpaperRegisterMedia${k}Listener`, f => { if (typeof f !== 'function') return; (E.midia[k] ??= new Set()).add(f); fala({ midia: 1 }); if (E.ult[k]) ST(() => tenta(f, E.ult[k]), 0); });
  E.ult.Status ??= { enabled: true };
  def('wallpaperRequestRandomFileForProperty', (p, f) => { if (typeof f === 'function') ST(() => tenta(f, p, ''), 0); });
  if (topo) {
    window.addEventListener('contextmenu', e => e.preventDefault());
    try {
      chrome.webview.addEventListener('message', ev => {
        const d = ev.data;
        if (!d || typeof d !== 'object' || !d.gc) return;
        ev.stopImmediatePropagation();
        if (d.som) { if (!E.pausado) E.som.forEach(f => tenta(f, d.som)); return; }
        if (d.midia) { for (const k in d.midia) { E.ult[k] = d.midia[k]; E.midia[k]?.forEach(f => tenta(f, d.midia[k])); } return; }
        if (d.props) { const m = {}; for (const k in d.props) if (JSON.stringify(d.props[k]) !== JSON.stringify(E.props[k])) m[k] = d.props[k]; E.props = d.props; if (Object.keys(m).length) E.muda.forEach(f => tenta(f, 'props', m)); }
        for (const k of ['cada', 'vol', 'pausado']) if (k in d && d[k] !== E[k]) { E[k] = d[k]; E.muda.forEach(f => tenta(f, k, d[k])); }
      });
    } catch { }
    const pronto = () => raf(() => raf(() => fala({ pronto: 1 })));
    if (document.readyState === 'complete') pronto(); else window.addEventListener('load', pronto);
  }
})();
