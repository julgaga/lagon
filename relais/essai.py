"""Essai complet du relais sur une base jetable : python3 -I essai.py BINAIRE"""
import json, os, subprocess, sys, tempfile, threading, time, urllib.error, urllib.request

PORT = "8799"
d = tempfile.mkdtemp()
env = {**os.environ, "LAGON_DONNEES": d, "LAGON_PORT": PORT}
def lancer():
    p = subprocess.Popen([sys.argv[1]], env=env, stdout=subprocess.DEVNULL); time.sleep(.6); return p
def appel(qui, methode, chemin, corps=None, ip=None):
    h = {"content-type": "application/json"}
    if qui: h["authorization"] = f"Bearer {qui['id']}.{qui['secret']}"
    if ip: h["x-forwarded-for"] = ip
    r = urllib.request.Request(f"http://127.0.0.1:{PORT}/lagon{chemin}", None if corps is None else json.dumps(corps).encode(), h, method=methode)
    try:
        with urllib.request.urlopen(r, timeout=40) as x: return x.status, json.loads(x.read())
    except urllib.error.HTTPError as e:
        t = e.read(); return e.code, (json.loads(t) if t[:1] == b"{" else t.decode())
def ok(nom, vrai, vu=""):
    print("ok " if vrai else "RATE", nom, "" if vrai else vu)
    if not vrai: ok.rate = True
ok.rate = False
p = lancer()
try:
    a, b, c = (appel(None, "POST", "/register", {})[1] for _ in range(3))
    ok("id de 8 caracteres", len(a["id"]) == 8 and a["id"] != b["id"])
    ok("mauvais secret refuse", appel({**a, "secret": "x"}, "GET", "/sync")[0] == 401)
    ok("sans jeton refuse", appel(None, "GET", "/sync")[0] == 401)
    ok("pseudo obligatoire", appel(a, "POST", "/friends", {"id": b["id"]})[0] == 400)
    for u, n in ((a, "Ana"), (b, "  Bob\n‮ "), (c, "Cle")): appel(u, "POST", "/me", {"name": n})
    ok("pas soi-meme", appel(a, "POST", "/friends", {"id": a["id"]})[0] == 400)
    ok("id inconnu", appel(a, "POST", "/friends", {"id": "ZZZZ-ZZZZ"})[0] == 404)
    ok("message refuse sans amitie", appel(a, "POST", "/messages", {"to": b["id"], "kind": "text", "body": {"text": "x"}, "nonce": "0"})[0] == 403)
    ok("demande", appel(a, "POST", "/friends", {"id": b["id"][:4].lower() + "-" + b["id"][4:]})[1] == {"friends": False})
    v = appel(b, "GET", "/sync")[1]; ok("demande recue", v["incoming"] == [{"id": a["id"], "name": "Ana"}] and v["me"]["name"] == "Bob", v)
    v = appel(a, "GET", "/sync")[1]; ok("nom cache avant accord", v["outgoing"] == [{"id": b["id"], "name": ""}], v)
    ok("acceptee", appel(b, "POST", "/friends", {"id": a["id"]})[1] == {"friends": True})
    vb = appel(b, "GET", "/sync")[1]; ok("amis et present", [(f["name"], f["online"]) for f in vb["friends"]] == [("Ana", True)], vb)
    # attente : le message arrive tout de suite
    res = {}
    t = threading.Thread(target=lambda: res.update(v=appel(b, "GET", f"/sync?rev={vb['rev']}&after={vb['last']}")[1], t=time.time())); t.start(); time.sleep(.5)
    depart = time.time(); m = appel(a, "POST", "/messages", {"to": b["id"], "kind": "text", "body": {"text": "salut <b>"}, "nonce": "n1"})[1]; t.join()
    ok("recu en direct", res["v"]["messages"] == [m] and res["t"] - depart < .5 and res["v"]["friends"][0]["unread"] == 1, res)
    ok("renvoi sans doublon", appel(a, "POST", "/messages", {"to": b["id"], "kind": "text", "body": {"text": "autre"}, "nonce": "n1"})[1] == m)
    ok("sticker invalide", appel(a, "POST", "/messages", {"to": b["id"], "kind": "sticker", "body": {"name": "<x>"}, "nonce": "n2"})[0] == 400)
    ok("trop gros", appel(a, "POST", "/messages", {"to": b["id"], "kind": "text", "body": {"text": "x" * 40000}, "nonce": "n3"})[0] == 413)
    appel(b, "POST", "/read", {"id": a["id"]}); ok("lu", appel(b, "GET", "/sync")[1]["friends"][0]["unread"] == 0)
    ok("un tiers ne lit rien", appel(c, "GET", f"/messages?with={a['id']}")[0] == 403 and appel(c, "GET", "/sync?after=0")[1]["messages"] == [])
    codes = [appel(a, "POST", "/messages", {"to": b["id"], "kind": "sticker", "body": {"name": "coeur"}, "nonce": f"s{i}"})[0] for i in range(25)]
    ok("limite d'envoi", 429 in codes and codes[0] == 200, codes)
    p.terminate(); p.wait(); p = lancer()
    v = appel(b, "GET", f"/sync?rev={vb['rev']}&after={m['id']}")[1]; ok("rattrape apres redemarrage", len(v["messages"]) == codes.count(200) and v["rev"] > vb["rev"], v)
    h = appel(b, "GET", f"/messages?with={a['id']}")[1]; ok("historique dans l'ordre", h["messages"][0] == m and [x["id"] for x in h["messages"]] == sorted(x["id"] for x in h["messages"]))
    appel(b, "DELETE", f"/friends/{a['id']}?block=true")
    ok("bloque : plus de messages ni de demande", appel(a, "POST", "/messages", {"to": b["id"], "kind": "text", "body": {"text": "x"}, "nonce": "z"})[0] == 403 and appel(a, "POST", "/friends", {"id": b["id"]})[0] == 404)
    appel(b, "POST", "/friends", {"id": a["id"]}); appel(a, "POST", "/friends", {"id": b["id"]})
    v = appel(b, "GET", "/sync")[1]; ok("renoue sans anciens non lus", v["friends"][0]["unread"] == 0, v)
    ok("inscriptions limitees par adresse", [appel(None, "POST", "/register", {}, "1.2.3.4")[0] for _ in range(11)][-2:] == [200, 429])
    ok("compte supprime", appel(a, "DELETE", "/me")[0] == 200 and appel(a, "GET", "/sync")[0] == 401 and appel(b, "GET", "/sync")[1]["friends"] == [])
    ok("copie de secours", os.path.exists(d + "/lagon-secours.db"))
finally:
    p.terminate()
sys.exit(ok.rate)
