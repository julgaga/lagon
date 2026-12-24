// Le strict minimum en JavaScript : appels a Tauri, lecteur officiel de
// Spotify et effet de verre. Tout le reste est en Rust.
(() => {
  const emit = (name, detail) =>
    window.dispatchEvent(new CustomEvent(name, { detail: JSON.stringify(detail) }));

  // Hors de Tauri (dans un navigateur), on charge de fausses donnees.
  let backend;
  function getBackend() {
    backend ??= window.__TAURI__
      ? Promise.resolve(window.__TAURI__.core.invoke)
      : new Promise((resolve) => {
          const script = document.createElement("script");
          script.src = "/demo.js";
          script.onload = () => resolve(window.demoInvoke);
          document.head.append(script);
        });
    return backend;
  }

  async function invoke(command, args) {
    const call = await getBackend();
    return JSON.stringify((await call(command, JSON.parse(args))) ?? null);
  }

  // ---- Lecteur officiel -------------------------------------------------
  let player;
  let sdk;

  function loadSdk() {
    sdk ??= new Promise((resolve, reject) => {
      window.onSpotifyWebPlaybackSDKReady = resolve;
      const script = document.createElement("script");
      script.src = "https://sdk.scdn.co/spotify-player.js";
      script.onerror = () => {
        sdk = undefined;
        reject(new Error("le lecteur ne s'est pas chargé"));
      };
      document.head.append(script);
    });
    return sdk;
  }

  async function startPlayer(volume) {
    if (!window.__TAURI__) {
      await getBackend();
      return window.demoPlayer(emit);
    }
    if (player) return;
    try {
      await loadSdk();
    } catch (error) {
      return emit("sp-fail", { type: "load", message: error.message });
    }
    player = new Spotify.Player({
      name: "Lagon",
      volume,
      enableMediaSession: true,
      getOAuthToken: (cb) =>
        invoke("access_token", "{}").then(
          (token) => cb(JSON.parse(token)),
          (error) => emit("sp-error", { message: String(error) }),
        ),
    });
    player.addListener("ready", ({ device_id }) => emit("sp-ready", { device_id }));
    player.addListener("not_ready", () => emit("sp-error", { message: "Lecteur hors ligne, reconnexion…" }));
    player.addListener("autoplay_failed", () => emit("sp-error", { message: "Appuie sur lecture pour lancer le son" }));
    player.addListener("playback_error", ({ message }) => emit("sp-error", { message }));
    for (const type of ["initialization_error", "authentication_error", "account_error"]) {
      player.addListener(type, ({ message }) => {
        // Libere le lecteur : une nouvelle connexion pourra le relancer.
        player?.disconnect();
        player = undefined;
        emit("sp-fail", { type, message });
      });
    }
    player.addListener("player_state_changed", (state) => {
      if (!state) return emit("sp-state", null);
      emit("sp-state", {
        paused: state.paused,
        position: state.position,
        duration: state.duration,
        shuffle: state.shuffle,
        repeat: state.repeat_mode,
        track: state.track_window.current_track,
      });
    });
    window.addEventListener("pointerdown", () => player?.activateElement(), { once: true });
    player.connect();
  }

  async function command(name, value) {
    if (!window.__TAURI__) return window.demoCommand(name, value);
    if (!player) throw "Le lecteur n'est pas prêt";
    if (name === "togglePlay") return toggle();
    await (value === undefined || value === null ? player[name]() : player[name](value));
  }

  function stopPlayer() {
    player?.disconnect();
    player = undefined;
  }

  // ---- Egaliseur et fondu ------------------------------------------------
  // Les filtres sont dans le cadre du lecteur (src-tauri/src/equalizer.js) : on
  // lui envoie les reglages, et on les renvoie quand un cadre se charge.
  const SDK_ORIGIN = "https://sdk.scdn.co";
  let equalizer;
  function toFrame(message) {
    for (const frame of document.querySelectorAll(`iframe[src^="${SDK_ORIGIN}/"]`)) {
      frame.contentWindow?.postMessage(message, SDK_ORIGIN);
    }
  }
  function setEqualizer(json) {
    equalizer = JSON.parse(json);
    toFrame({ lagonEq: equalizer });
  }
  window.addEventListener("message", (event) => {
    if (event.origin !== SDK_ORIGIN) return;
    if ("lagonSpectrum" in (event.data ?? {})) spectrum = event.data.lagonSpectrum;
    if (event.data?.lagonFaded) faded?.(event.data.lagonFaded);
    const status = event.data?.lagonEq;
    if (!status) return;
    if (status === "ready" && equalizer) event.source.postMessage({ lagonEq: equalizer }, SDK_ORIGIN);
    emit("eq-status", status);
  });

  let faded;
  let fades = 0;
  let pausing = false;
  /// Baisse le son puis met en pause. Un nouvel appui pendant le fondu l'annule.
  async function toggle() {
    if (pausing) {
      pausing = false;
      return toFrame({ lagonFade: "in" });
    }
    const state = await player.getCurrentState();
    if (!state || state.paused) return player.togglePlay();
    const id = ++fades;
    pausing = true;
    toFrame({ lagonFade: id });
    await new Promise((resolve) => {
      faded = (done) => done === id && resolve();
      setTimeout(resolve, 900);
    });
    if (!pausing || id !== fades) return;
    pausing = false;
    await player.pause();
  }

  // ---- Visualiseur --------------------------------------------------------
  let spectrum = null;

  // Son invente pour la demo dans un navigateur.
  function demoSpectrum(time) {
    const beat = Math.exp(-((time / 480) % 1) * 4);
    return Array.from({ length: 48 }, (_, i) => 255 * Math.min(1, Math.max(0, beat * Math.exp(-i / 7) + 0.42 * Math.abs(Math.sin(i * 0.7 + time / 300) * Math.cos(i * 0.31 - time / 510)) * (1 - i / 90))));
  }

  /// Point du contour du disque (ou de la cassette) a l'angle `a`, et direction vers l'exterieur.
  function outline(a, w, h, round) {
    const [dx, dy] = [Math.cos(a), Math.sin(a)];
    if (round) return [(dx * w) / 2, (dy * h) / 2, dx, dy];
    const scale = Math.min(w / 2 / Math.abs(dx || 1e-9), h / 2 / Math.abs(dy || 1e-9));
    return [dx * scale, dy * scale, dx, dy];
  }

  /// Barres autour du disque voisin, tant que `canvas` est affiche.
  function visualize(canvas, playing) {
    const paint = canvas.getContext("2d");
    const heights = new Float32Array(48);
    let last = performance.now();
    let color = "#fff";
    let checked = 0;
    let quiet = false;
    const frame = (now) => {
      if (!canvas.isConnected) return;
      requestAnimationFrame(frame);
      // Inutile de suivre un ecran a 144 images par seconde.
      if (now - last < (document.documentElement.classList.contains("light") ? 30 : 15)) return;
      // Rien a entendre : un coup d'oeil de temps en temps suffit.
      if (quiet && !playing() && now - last < 250) return;
      const disc = canvas.parentElement.querySelector(".disc");
      if (!disc) return;
      if (window.__TAURI__) toFrame({ lagonSpectrum: true });
      const data = window.__TAURI__ ? spectrum : playing() ? demoSpectrum(now) : null;
      const step = Math.min(100, now - last);
      last = now;
      let loud = 0;
      heights.forEach((old, i) => {
        const next = (data?.[i] ?? 0) / 255;
        const ease = next > old ? 1 - Math.exp(-step / 28) : 1 - Math.exp(-step / 170);
        heights[i] = old + (next - old) * ease;
        loud = Math.max(loud, heights[i]);
      });
      if (now > checked) {
        checked = now + 400;
        color = getComputedStyle(canvas).color;
      }
      const ratio = Math.min(2, devicePixelRatio);
      const [dw, dh] = [disc.offsetWidth, disc.offsetHeight];
      const [w, h] = [dw * 1.56, dh + dw * 0.56];
      if (canvas.width !== Math.round(w * ratio) || canvas.height !== Math.round(h * ratio)) {
        canvas.width = Math.round(w * ratio);
        canvas.height = Math.round(h * ratio);
        canvas.style.width = `${w}px`;
        canvas.style.height = `${h}px`;
      }
      const still = loud < 0.01;
      if (still && quiet) return;
      quiet = still;
      paint.setTransform(ratio, 0, 0, ratio, 0, 0);
      paint.clearRect(0, 0, w, h);
      const bass = (heights[2] + heights[4] + heights[6] + heights[8]) / 4;
      disc.style.scale = (1 + bass * 0.022).toFixed(4);
      if (loud < 0.01) return;
      const gap = dw * 0.035 + (dw * bass * 0.022) / 2;
      paint.translate(w / 2, h / 2);
      paint.strokeStyle = color;
      paint.lineCap = "round";
      // Graves en haut, loin du titre ecrit dessous ; deux moities en miroir.
      for (const [width, alpha] of [[dw * 0.026, 0.16], [dw * 0.0095, 0.95]]) {
        paint.lineWidth = width;
        for (let i = 0; i < 96; i++) {
          const band = i < 48 ? i : 95 - i;
          const value = heights[band];
          if (value < 0.015) continue;
          const a = -Math.PI / 2 + ((i + 0.5) / 96) * 2 * Math.PI;
          const reach = dw * (0.09 + 0.13 * (1 - band / 48) ** 2);
          const [x, y, nx, ny] = outline(a, dw, dh, !disc.classList.contains("tape"));
          paint.globalAlpha = alpha * (0.3 + 0.7 * value);
          paint.beginPath();
          paint.moveTo(x + nx * gap, y + ny * gap);
          paint.lineTo(x + nx * (gap + value * reach), y + ny * (gap + value * reach));
          paint.stroke();
        }
      }
      paint.globalAlpha = 1;
    };
    requestAnimationFrame(frame);
  }

  // ---- Visite guidee ------------------------------------------------------
  let lighting = 0;
  /// Eclaire l'element `selector` et place la carte a cote, en suivant ses mouvements.
  function spotlight(light, card, selector) {
    const mine = ++lighting;
    const gap = 18;
    const clamp = (v, max) => Math.max(gap, Math.min(v, max - gap));
    const follow = () => {
      if (mine !== lighting || !light.isConnected) return;
      requestAnimationFrame(follow);
      const [W, H] = [innerWidth, innerHeight];
      const [w, h] = [card.offsetWidth, card.offsetHeight];
      const target = selector && document.querySelector(selector);
      if (!target) {
        // Rien a montrer : un point au centre, donc tout est assombri.
        light.style.cssText = `left:${W / 2}px;top:${H / 2}px;width:0;height:0;border-radius:50%`;
        card.style.transform = `translate(${(W - w) / 2}px, ${(H - h) / 2}px)`;
        return;
      }
      const box = target.getBoundingClientRect();
      const left = Math.max(6, box.left - 8);
      const top = Math.max(6, box.top - 8);
      const right = Math.min(W - 6, box.right + 8);
      const bottom = Math.min(H - 6, box.bottom + 8);
      const radius = parseFloat(getComputedStyle(target).borderTopLeftRadius) || 20;
      light.style.cssText = `left:${left}px;top:${top}px;width:${right - left}px;height:${bottom - top}px;border-radius:${radius + 8}px`;
      const middle = clamp((left + right - w) / 2, W - w);
      let x;
      let y;
      if (W - right > w + gap * 2) [x, y] = [right + gap, clamp((top + bottom - h) / 2, H - h)];
      else if (H - bottom > h + gap * 2) [x, y] = [middle, bottom + gap];
      else if (top > h + gap * 2) [x, y] = [middle, top - h - gap];
      else if (left > w + gap * 2) [x, y] = [left - w - gap, clamp((top + bottom - h) / 2, H - h)];
      else [x, y] = [W - w - gap * 2, H - h - gap * 2];
      card.style.transform = `translate(${x}px, ${y}px)`;
    };
    follow();
  }

  // ---- Fenetres -----------------------------------------------------------
  // Relaie un evenement Tauri vers la page.
  function forward(name) {
    window.__TAURI__?.event.listen(name, (event) => emit(name, event.payload));
  }
  function send(target, name, payload) {
    window.__TAURI__?.event.emitTo(target, name, JSON.parse(payload));
  }
  const copy = (text) => navigator.clipboard.writeText(text);
  /// Lettres des touches `codes`, ou rien si le clavier est inconnu.
  async function keyNames(codes) {
    if (!window.__TAURI__) return null;
    const map = await navigator.keyboard?.getLayoutMap();
    const names = codes.split(",").map((code) => map?.get(code));
    return names.every(Boolean) ? names.join("\n") : null;
  }
  const isMini = () => window.LAGON_MINI === true || location.search.includes("mini");
  const isApp = () => Boolean(window.__TAURI__);
  /// Vrai si l'affichage est calcule par le processeur, sans carte graphique.
  function isSlow() {
    const gl = document.createElement("canvas").getContext("webgl");
    if (!gl) return true;
    const info = gl.getExtension("WEBGL_debug_renderer_info");
    const name = String(info ? gl.getParameter(info.UNMASKED_RENDERER_WEBGL) : "");
    gl.getExtension("WEBGL_lose_context")?.loseContext();
    return /swiftshader|basic render|llvmpipe|software/i.test(name);
  }

  // Pixels d'une pochette reduite, pour en tirer les couleurs.
  async function pixels(url) {
    const image = new Image();
    image.crossOrigin = "anonymous";
    image.src = url;
    await image.decode();
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 40;
    const context = canvas.getContext("2d", { willReadFrequently: true });
    context.drawImage(image, 0, 0, 40, 40);
    return new Uint8Array(context.getImageData(0, 0, 40, 40).data.buffer);
  }

  // Sans mouvement, le plein ecran masque ses commandes.
  let idle;
  function awake() {
    document.body?.classList.remove("idle");
    clearTimeout(idle);
    idle = setTimeout(() => document.body.classList.add("idle"), 2600);
  }
  for (const type of ["pointermove", "pointerdown", "keydown"]) {
    window.addEventListener(type, awake, { passive: true });
  }

  // ---- Verre liquide ----------------------------------------------------
  // Pour chaque element [data-glass], on dessine une carte de deplacement a
  // sa taille : les pixels du fond sont devies pres du bord, comme par une
  // lentille. WebView2 sait l'appliquer dans backdrop-filter.
  const SVG = "http://www.w3.org/2000/svg";
  const sizes = new WeakMap();
  let defs;
  let counter = 0;

  function lensMap(width, height, radius, bezel) {
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    const context = canvas.getContext("2d");
    const image = context.createImageData(width, height);
    const cx = width / 2;
    const cy = height / 2;
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const px = x + 0.5 - cx;
        const py = y + 0.5 - cy;
        const qx = Math.abs(px) - (cx - radius);
        const qy = Math.abs(py) - (cy - radius);
        const ox = Math.max(qx, 0);
        const oy = Math.max(qy, 0);
        const corner = Math.hypot(ox, oy);
        const depth = radius - corner - Math.min(Math.max(qx, qy), 0);
        let dx = 0;
        let dy = 0;
        if (depth < bezel) {
          const force = (1 - Math.max(depth, 0) / bezel) ** 2.2;
          const nx = corner > 0 ? ox / corner : qx > qy ? 1 : 0;
          const ny = corner > 0 ? oy / corner : qx > qy ? 0 : 1;
          dx = -Math.sign(px) * nx * force;
          dy = -Math.sign(py) * ny * force;
        }
        const i = (y * width + x) * 4;
        image.data[i] = 128 + dx * 127;
        image.data[i + 1] = 128 + dy * 127;
        image.data[i + 2] = 128;
        image.data[i + 3] = 255;
      }
    }
    context.putImageData(image, 0, 0);
    return canvas.toDataURL();
  }

  function make(name, attributes) {
    const node = document.createElementNS(SVG, name);
    for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
    return node;
  }

  function renderGlass(element) {
    const width = Math.round(element.offsetWidth);
    const height = Math.round(element.offsetHeight);
    if (width < 8 || height < 8) return;
    const style = getComputedStyle(element);
    const radius = Math.min(parseFloat(style.borderTopLeftRadius) || 0, width / 2, height / 2);
    const scale = parseFloat(style.getPropertyValue("--refraction")) || 0;
    const key = `${width}x${height}r${radius}s${scale}`;
    if (sizes.get(element) === key) return;
    sizes.set(element, key);
    if (scale === 0) {
      element.style.removeProperty("--lens");
      return;
    }
    if (!defs) {
      const svg = make("svg", { width: 0, height: 0, "aria-hidden": "true", style: "position:absolute" });
      defs = make("defs", {});
      svg.append(defs);
      document.body.append(svg);
    }
    const id = (element.dataset.lens ??= `lens-${++counter}`);
    document.getElementById(id)?.remove();
    const filter = make("filter", {
      id, x: 0, y: 0, width, height, filterUnits: "userSpaceOnUse",
      primitiveUnits: "userSpaceOnUse", "color-interpolation-filters": "sRGB",
    });
    const bezel = Math.min(34, height / 2, width / 2);
    filter.append(
      make("feImage", { href: lensMap(width, height, radius, bezel), x: 0, y: 0, width, height, result: "map", preserveAspectRatio: "none" }),
      make("feDisplacementMap", { in: "SourceGraphic", in2: "map", scale, xChannelSelector: "R", yChannelSelector: "G" }),
    );
    defs.append(filter);
    element.style.setProperty("--lens", `url(#${id})`);
  }

  const resize = new ResizeObserver((entries) => entries.forEach((e) => renderGlass(e.target)));
  function eachGlass(root, action) {
    if (root.nodeType !== 1) return;
    if (root.matches("[data-glass]")) action(root);
    root.querySelectorAll("[data-glass]").forEach(action);
  }
  function drop(element) {
    resize.unobserve(element);
    if (element.dataset.lens) document.getElementById(element.dataset.lens)?.remove();
  }
  document.addEventListener("DOMContentLoaded", () => {
    new MutationObserver((changes) => {
      for (const change of changes) {
        change.removedNodes.forEach((n) => eachGlass(n, drop));
        change.addedNodes.forEach((n) => eachGlass(n, (e) => resize.observe(e)));
      }
    }).observe(document.body, { childList: true, subtree: true });
    eachGlass(document.body, (e) => resize.observe(e));
  });
  function refreshGlass() {
    document.querySelectorAll("[data-glass]").forEach(renderGlass);
  }

  // ---- Reflet qui suit la souris ------------------------------------------
  let hovered;
  document.addEventListener("pointermove", (event) => {
    const card = event.target.closest?.(".tilt");
    if (hovered && hovered !== card) {
      hovered.style.removeProperty("--rx");
      hovered.style.removeProperty("--ry");
    }
    hovered = card;
    if (!card) return;
    const box = card.getBoundingClientRect();
    const x = (event.clientX - box.left) / box.width;
    const y = (event.clientY - box.top) / box.height;
    card.style.setProperty("--mx", `${x * 100}%`);
    card.style.setProperty("--my", `${y * 100}%`);
    card.style.setProperty("--ry", `${(x - 0.5) * 10}deg`);
    card.style.setProperty("--rx", `${(0.5 - y) * 10}deg`);
  }, { passive: true });

  window.bridge = { isSlow, invoke, startPlayer, stopPlayer, command, refreshGlass, forward, send, isMini, isApp, pixels, copy, setEqualizer, visualize, spotlight, keyNames };
})();
