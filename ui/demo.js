// Fausses donnees pour travailler l'interface dans un navigateur, sans compte.
// Jamais charge dans l'application Windows.
(() => {
  const cover = (a, b, c, seed) => {
    const shapes = [
      `<circle cx="300" cy="120" r="150" fill="${c}"/><rect y="250" width="400" height="150" fill="${b}"/>`,
      `<path d="M0 400 L200 80 L400 400Z" fill="${c}"/><circle cx="290" cy="110" r="46" fill="${b}"/>`,
      `<path d="M0 260 Q100 160 200 260 T400 260 V400 H0Z" fill="${b}"/><path d="M0 320 Q100 230 200 320 T400 320 V400 H0Z" fill="${c}"/>`,
      `<circle cx="200" cy="200" r="150" fill="${b}"/><circle cx="200" cy="200" r="90" fill="${c}"/><circle cx="200" cy="200" r="34" fill="${a}"/>`,
    ];
    return "data:image/svg+xml," + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 400"><rect width="400" height="400" fill="${a}"/>${shapes[seed % 4]}</svg>`);
  };
  const albums = [
    ["Marée basse", "Ondine Rey", "#0d5c63", "#ffd9a0", "#ff7f51"],
    ["Néons mouillés", "Kilomètre 9", "#2b1055", "#ff4d8d", "#7597de"],
    ["Serre chaude", "Palmarium", "#123524", "#f4d35e", "#3e9b5f"],
    ["Orbite lente", "Satellite Jo", "#101935", "#9ad1d4", "#e5446d"],
    ["Café froid", "Les Matinaux", "#4a2c2a", "#f6ae99", "#f2e9dc"],
    ["Grand large", "Ondine Rey", "#14365d", "#6fd6d6", "#f3f7f0"],
    ["Toits de zinc", "Nora & le Chat", "#39424e", "#e8b04b", "#aab7c4"],
    ["Papier peint", "Studio Violet", "#5b2a86", "#a5e6ba", "#f786aa"],
  ].map(([name, artist, a, b, c], i) => ({
    id: `al${i}`, uri: `spotify:album:al${i}`, name, type: "album", release_date: new Date(Date.now() - (i + 1) * 13 * 864e5).toISOString().slice(0, 10), total_tracks: 5,
    artists: [{ name: artist, id: artist.replace(/\W/g, ""), uri: `spotify:artist:${artist.replace(/\W/g, "")}` }], images: [{ url: cover(a, b, c, i), width: 640 }],
  }));
  const titles = ["Sous la surface", "Dernier métro", "Verre dépoli", "Rien ne presse", "Sel sur la peau"];
  const suffix = ["", " (nuit)", ", encore", " II", " en mer", " lent", " au matin", " bleu"];
  const tracks = albums.flatMap((album, a) => titles.map((title, t) => ({
    id: `t${a}${t}`, uri: `spotify:track:t${a}${t}`, name: title + suffix[a], type: "track",
    duration_ms: 61000 + ((a * 37 + t * 23) % 90) * 1000, artists: album.artists, album,
  })));
  const playlists = ["Route de nuit", "Concentration", "Dimanche pluie", "Sport", "Découvertes", "Soirée terrasse"].map((name, i) => ({
    id: `pl${i}`, uri: `spotify:playlist:pl${i}`, name, type: "playlist", description: "", owner: { display_name: "Julien", id: i === 4 ? "spotify" : "demo" },
    images: albums[(i * 3 + 1) % 8].images, items: { total: 20 },
  }));
  const page = (items, query) => {
    const offset = Number(query.offset ?? 0);
    const limit = Number(query.limit ?? 20);
    return { items: items.slice(offset, offset + limit), total: items.length, offset, limit, next: offset + limit < items.length ? "x" : null };
  };

  let emit = () => {};
  const state = { index: 0, paused: true, at: performance.now(), position: 14000, shuffle: false, repeat: 0 };
  // ?retard=ms : le son met un moment a partir, comme avec le vrai lecteur.
  const late = Number(new URLSearchParams(location.search).get("retard") ?? 0);
  const position = () => state.position + (state.paused ? 0 : Math.max(0, performance.now() - state.at));
  window.demoState = () => ({ uri: tracks[state.index].uri, paused: state.paused, position: position() });
  const push = () => {
    const track = tracks[state.index];
    emit("sp-state", { paused: state.paused, position: position(), duration: track.duration_ms, shuffle: state.shuffle, repeat: state.repeat, track });
  };
  const jump = (index) => Object.assign(state, { index: (index + tracks.length) % tracks.length, position: 0, at: performance.now(), paused: false });
  const pause = (paused) => Object.assign(state, { position: position(), at: performance.now(), paused });

  // Fin du titre : le suivant s'enchaine, sauf si un seul titre a ete demande.
  setInterval(() => {
    if (state.paused || position() < tracks[state.index].duration_ms) return;
    if (state.single) Object.assign(state, { paused: true, position: 0 });
    else jump(state.index + 1);
    push();
  }, 100);
  window.demoPlayer = (send) => {
    emit = send;
    emit("sp-ready", { device_id: "demo" });
    push();
  };
  window.demoCommand = async (name, value) => {
    if (name === "togglePlay") pause(!state.paused);
    if (name === "nextTrack") jump(state.index + 1);
    if (name === "previousTrack") jump(state.index - 1);
    if (name === "pause") pause(true);
    if (name === "resume") pause(false);
    if (name === "seek") Object.assign(state, { position: value, at: performance.now() });
    push();
  };

  const lines = ["La lumière descend sur le quai", "On compte les bateaux qui rentrent", "Tu dis que rien ne presse", "Et la mer te donne raison", "Garde un peu de sel pour demain", "Garde un peu de bleu pour l'hiver", "On n'a pas besoin de carte", "Le courant connaît la maison", "La lumière revient sur le quai"];
  const synced = lines.map((line, i) => `[00:${String(2 + i * 6).padStart(2, "0")}.00] ${line}`).join("\n");

  const followed = new Set(albums.slice(0, 5).map((a) => a.artists[0].uri));

  window.demoInvoke = async (command, args) => {
    await new Promise((r) => setTimeout(r, 120));
    if (command === "login" && location.search.includes("wait")) return new Promise(() => {});
    if (command === "login") window.demoAllowed = true;
    if (command === "restore") return !location.search.includes("login");
    if (command === "version") return "0.3.0";
    if (command === "set_shortcuts") return [];
    if (command === "discord") return true;
    if (command === "install_update") throw "accès refusé";
    if (command === "check_update") return location.search.includes("update") ? "0.4.0" : null;
    if (command === "lyrics" && location.search.includes("missing")) return null;
    if (command === "lyrics") return { synced_lyrics: synced, plain_lyrics: lines.join("\n"), instrumental: false };
    // Avec ?relais=nom, parle a un vrai relais de test servi sous /relais.
    const relay = new URLSearchParams(location.search).get("relais");
    if (command === "social_exists") return Boolean(localStorage.getItem("relais-" + relay));
    if (command === "social_forget") return localStorage.removeItem("relais-" + relay);
    if (command === "social") {
      if (!relay) throw "HORS_LIGNE";
      const send = async (path, options) => {
        const r = await fetch("/relais" + path, options).catch(() => { throw "HORS_LIGNE"; });
        if (r.status === 401) throw "ID_INCONNU";
        const v = await r.json().catch(() => { throw "HORS_LIGNE"; });
        if (!r.ok) throw v.error;
        return v;
      };
      const json = { "content-type": "application/json" };
      let me = localStorage.getItem("relais-" + relay);
      if (!me) localStorage.setItem("relais-" + relay, me = JSON.stringify(await send("/register", { method: "POST" })));
      const { id, secret } = JSON.parse(me);
      return send(args.path, { method: args.method, headers: { ...json, authorization: `Bearer ${id}.${secret}` }, body: args.body ? JSON.stringify(args.body) : undefined });
    }
    if (command !== "api") return null;
    const { method, path, body } = args;
    const query = Object.fromEntries(args.query);
    const id = path.split("/")[2];
    if (path === "/me/player/play") {
      const uri = body?.uris?.[0] ?? body?.offset?.uri;
      const album = albums.findIndex((a) => a.uri === body?.context_uri);
      state.single = body?.uris?.length === 1;
      jump(uri ? tracks.findIndex((t) => t.uri === uri) : Math.max(album, 0) * 5);
      state.position = body?.position_ms ?? 0;
      state.at += late;
      setTimeout(push, late);
      return null;
    }
    if (path === "/me/player/shuffle") { state.shuffle = query.state === "true"; push(); return null; }
    if (path === "/me/player/repeat") { state.repeat = { off: 0, context: 1, track: 2 }[query.state]; push(); return null; }
    if (method === "POST" && location.search.includes("scope")) throw "Spotify 403 : Insufficient client scope";
    if (method === "POST" && path === "/me/playlists") return { id: "neuve" };
    if (path === "/me/library" && query.uris.includes(":artist:")) {
      if (location.search.includes("scope") && !window.demoAllowed) throw "Spotify 403 : Insufficient client scope";
      followed[method === "PUT" ? "add" : "delete"](query.uris);
      return null;
    }
    if (method !== "GET") return null;
    if (path === "/me") return { display_name: "Julien", id: "demo" };
    if (path === "/me/playlists") return page(playlists, query);
    if (path === "/me/tracks") return page(tracks.map((track) => ({ track })), query);
    if (path === "/me/top/tracks") return page(tracks.filter((_, i) => i % 4 === 1), query);
    if (path === "/me/player/recently-played") return { items: tracks.filter((_, i) => i % 5 === 0).map((track) => ({ track })) };
    if (path === "/me/player/queue") return { queue: tracks.slice(state.index + 1, state.index + 9) };
    if (path === "/me/player/devices") return { devices: [{ id: "demo", name: "Lagon", type: "Computer", is_active: true }, { id: "tel", name: "Téléphone", type: "Smartphone" }] };
    const crew = [...new Map(albums.map((a) => [a.artists[0].id, { ...a.artists[0], type: "artist", images: a.images }])).values()];
    if (path === "/me/following" && location.search.includes("scope") && !window.demoAllowed) throw "Spotify 403 : Insufficient client scope";
    if (path === "/me/following") {
      const all = crew.filter((a) => followed.has(a.uri));
      const from = query.after ? all.findIndex((a) => a.id === query.after) + 1 : 0;
      const items = all.slice(from, from + 2);
      const more = from + 2 < all.length;
      return { artists: { items, next: more ? "x" : null, cursors: { after: more ? items.at(-1).id : null }, total: all.length } };
    }
    if (path === "/me/top/artists") return page(crew, query);
    if (path === "/me/library/contains" && query.uris.includes(":artist:") && location.search.includes("scope") && !window.demoAllowed) throw "Spotify 403 : Insufficient client scope";
    if (path === "/me/library/contains" && query.uris.includes(":artist:")) return [followed.has(query.uris)];
    if (path === "/me/library/contains") return [true];
    if (path === "/search") {
      if (location.search.includes("slow")) await new Promise((r) => setTimeout(r, Math.max(0, 1600 - query.q.length * 200)));
      const q = query.q.toLowerCase().replace('artist:', '').replaceAll('"', '').replace(/ year:.*/, '');
      const match = (x) => (x.name + " " + (x.artists?.[0].name ?? "")).toLowerCase().includes(q);
      const people = [...new Map(albums.map((a) => [a.artists[0].id, { ...a.artists[0], type: 'artist', images: a.images }])).values()];
      return { artists: page(people.filter(match), query), tracks: page(tracks.filter(match), query), albums: page(albums.filter(match), query), playlists: page(playlists.filter(match), query) };
    }
    const artist = { id, type: "artist", name: albums.find((a) => a.artists[0].id === id)?.artists[0].name, uri: `spotify:artist:${id}`, images: albums.find((a) => a.artists[0].id === id)?.images };
    if (path.endsWith("/albums")) return page(albums.filter((a) => a.artists[0].id === id), query);
    if (path.startsWith("/artists/")) return artist;
    if (path.endsWith("/items")) return page(tracks.slice(3, 33).map((item) => ({ item })), query);
    if (path.startsWith("/playlists/")) return playlists.find((p) => p.id === id);
    if (path.startsWith("/albums/")) {
      const album = albums.find((a) => a.id === id);
      return { ...album, tracks: page(tracks.filter((t) => t.album === album).map(({ album: _, ...t }) => t), { limit: 50 }) };
    }
    throw `Démo : ${path} inconnu`;
  };
})();
