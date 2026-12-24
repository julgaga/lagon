// Egaliseur, visualiseur et fondu a la pause. Injecte dans le cadre du lecteur Spotify, avant son propre code. Le lecteur
// joue le titre dans un element <video> ou <audio> jamais ajoute a la page : on
// le repere quand il se lance, et on fait passer son son par les filtres.
// Tant que ni l'egaliseur ni le visualiseur n'a servi, rien n'est touche.
(() => {
  if (location.origin !== "https://sdk.scdn.co" || window === window.parent) return;
  const BANDS = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
  const nativePlay = HTMLMediaElement.prototype.play;
  const attached = new WeakSet();
  let state = { on: false, dj: false, gains: BANDS.map(() => 0) };
  let visual = false;
  let pending = false;
  let element;
  let chain;

  const report = (status) => parent.postMessage({ lagonEq: status }, "*");

  function build() {
    const context = new AudioContext({ latencyHint: "playback" });
    const input = context.createGain();
    const preamp = context.createGain();
    const filters = BANDS.map((frequency, i) => {
      const filter = context.createBiquadFilter();
      filter.type = i === 0 ? "lowshelf" : i === BANDS.length - 1 ? "highshelf" : "peaking";
      filter.frequency.value = frequency;
      filter.Q.value = 1.2;
      return filter;
    });
    const limiter = context.createDynamicsCompressor();
    limiter.threshold.value = -3;
    limiter.knee.value = 0;
    limiter.ratio.value = 20;
    limiter.attack.value = 0.003;
    limiter.release.value = 0.15;
    [preamp, ...filters, limiter].reduce((from, to) => from.connect(to));
    const output = context.createGain();
    limiter.connect(output);
    input.connect(output);
    output.connect(context.destination);
    const meter = context.createAnalyser();
    meter.fftSize = 4096;
    meter.smoothingTimeConstant = 0.6;
    // Mesure apres les filtres : le visualiseur montre ce qu'on entend.
    output.connect(meter);
    // Le son passe par ici : si Windows suspend la sortie, on la relance.
    context.addEventListener("statechange", () => {
      if (context.state !== "running" && element && !element.paused) context.resume();
    });
    return { context, input, preamp, filters, output, meter, on: false };
  }

  function apply() {
    if (!chain) return;
    const now = chain.context.currentTime;
    // Baisse d'abord le niveau pour que les bandes montees ne saturent pas ;
    // 1,7 dB : gain ajoute d'office par le limiteur.
    const boost = Math.max(0, ...state.gains);
    // En mode DJ, on doit entendre une bande monter : le limiteur fait le reste.
    const share = state.dj ? 0.3 : 0.6;
    chain.preamp.gain.setTargetAtTime(10 ** ((-share * boost - 1.7) / 20), now, 0.03);
    // En mode DJ, le bas de la course coupe vraiment (-32 dB).
    const cut = (gain) => (state.dj && gain < -6 ? -6 + ((gain + 6) * 26) / 6 : gain);
    chain.filters.forEach((filter, i) => filter.gain.setTargetAtTime(cut(state.gains[i]), now, 0.03));
    if (chain.on === state.on) return;
    chain.on = state.on;
    chain.input.disconnect();
    chain.input.connect(state.on ? chain.preamp : chain.output);
  }

  async function attach() {
    if (pending) return;
    pending = true;
    await plug().finally(() => (pending = false));
  }

  async function plug() {
    const target = element;
    if (!target) return;
    if (!attached.has(target)) {
      if (!state.on && !visual) return;
      chain ??= build();
      const wait = new Promise((resolve) => setTimeout(resolve, 1500));
      await Promise.race([chain.context.resume(), wait]);
      // Brancher sur une sortie arretee couperait le son.
      if (chain.context.state !== "running") return report("blocked");
      if (attached.has(target)) return;
      try {
        chain.context.createMediaElementSource(target).connect(chain.input);
      } catch {
        return report("blocked");
      }
      attached.add(target);
      listen(target);
    } else if (chain.context.state !== "running") {
      chain.context.resume();
    }
    apply();
    report(state.on ? "active" : "off");
  }

  // ---- Visualiseur ---------------------------------------------------------
  const BARS = 48;
  let retry = 0;

  // Hauteur de chaque barre (0 a 255), des graves aux aigus.
  function spectrum() {
    visual = true;
    if (!element || element.paused) return null;
    if (!attached.has(element)) {
      if (performance.now() > retry) {
        retry = performance.now() + 3000;
        attach();
      }
      return null;
    }
    const { meter, context } = chain;
    const bins = new Float32Array(meter.frequencyBinCount);
    meter.getFloatFrequencyData(bins);
    const width = context.sampleRate / meter.fftSize;
    // Meme hauteur quel que soit le volume choisi.
    const lift = Math.min(40, -20 * Math.log10(Math.max(0.001, element.volume)));
    const edge = (i) => 40 * (14000 / 40) ** (i / BARS);
    return Uint8Array.from({ length: BARS }, (_, i) => {
      const from = Math.floor(edge(i) / width);
      const to = Math.max(from + 1, Math.ceil(edge(i + 1) / width));
      let peak = -Infinity;
      for (let b = from; b < to; b++) peak = Math.max(peak, bins[b]);
      // Les aigus sont naturellement plus faibles : on les remonte un peu.
      return 255 * Math.min(1, Math.max(0, (peak + lift + (i / BARS) * 22 + 72) / 52));
    });
  }

  // Un titre qui avance sans le moindre son : le branchement n'a pas marche.
  function listen(target) {
    const samples = new Float32Array(chain.meter.fftSize);
    let silent = 0;
    let last = target.currentTime;
    const timer = setInterval(() => {
      const moving = target.currentTime !== last && !target.paused && !target.muted && target.volume > 0;
      last = target.currentTime;
      if (!moving) return;
      chain.meter.getFloatTimeDomainData(samples);
      if (samples.some((v) => v !== 0)) return clearInterval(timer);
      if (++silent === 16) {
        clearInterval(timer);
        report("silent");
      }
    }, 500);
  }

  // ---- Fondu ---------------------------------------------------------------
  // Le lecteur croit regler le volume lui-meme : on multiplie juste sa valeur.
  const volume = Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype, "volume");
  const wanted = new WeakMap();
  const FADE = 500;
  let level = 1;
  let fading;

  Object.defineProperty(HTMLMediaElement.prototype, "volume", {
    ...volume,
    get() {
      return wanted.get(this) ?? volume.get.call(this);
    },
    set(value) {
      volume.set.call(this, value * level);
      wanted.set(this, value);
    },
  });

  function fade(to) {
    fading?.stop();
    const target = element;
    if (!target) return Promise.resolve();
    if (!wanted.has(target)) wanted.set(target, volume.get.call(target));
    const from = level;
    const start = performance.now();
    return new Promise((resolve) => {
      const step = () => {
        // Calcule sur l'heure : une minuterie ralentie ne rallonge pas le fondu.
        const t = Math.min(1, (performance.now() - start) / FADE);
        level = from + (to - from) * t * t * (3 - 2 * t);
        volume.set.call(target, wanted.get(target) * level);
        if (t === 1) end();
      };
      const timer = setInterval(step, 15);
      const end = () => {
        clearInterval(timer);
        fading = undefined;
        resolve();
      };
      fading = { stop: end };
    });
  }

  async function fadeOut() {
    if (element && !element.paused) await fade(0);
    // Si la pause n'arrive pas, le son revient.
    setTimeout(() => level === 0 && element && !element.paused && fade(1), 1500);
  }

  // Touches multimedia du clavier : elles parlent directement au lecteur.
  const setHandler = MediaSession.prototype.setActionHandler;
  MediaSession.prototype.setActionHandler = function (action, handler) {
    const faded = action === "pause" && handler;
    return setHandler.call(this, action, faded ? (details) => fadeOut().then(() => handler(details)) : handler);
  };

  HTMLMediaElement.prototype.play = function (...args) {
    element = this;
    if (level < 1) fade(1);
    const playing = nativePlay.apply(this, args);
    attach();
    return playing;
  };

  window.addEventListener("message", (event) => {
    if (event.source !== parent) return;
    if (event.data?.lagonSpectrum) {
      event.stopImmediatePropagation();
      return parent.postMessage({ lagonSpectrum: spectrum() }, "*");
    }
    const order = event.data?.lagonFade;
    if (order) {
      event.stopImmediatePropagation();
      if (order === "in") fade(1);
      else fadeOut().then(() => parent.postMessage({ lagonFaded: order }, "*"));
      return;
    }
    const next = event.data?.lagonEq;
    if (!next) return;
    event.stopImmediatePropagation();
    state = {
      on: next.on === true,
      dj: next.dj === true,
      gains: BANDS.map((_, i) => Math.min(12, Math.max(-12, Number(next.gains?.[i]) || 0))),
    };
    if (element && (!element.paused || attached.has(element))) attach();
    else apply();
  });
  report("ready");
})();
