#!/usr/bin/env python3
"""Generates the three Ceibo logo directions as self-contained HTML artboards.
Usage: python3 design/ceibo-cap/gen_brand.py [out-dir]   (default: this folder)"""
import sys, pathlib

# Each mark draws into a 100x100 box. Classes: .pet = petals (gray when idle, ceibo gradient when recording),
# .dot = the record dot (gray when idle, red when recording).
MARKS = {
 "flor": dict(file="09-logo-flor.html", title="Flor de ceibo", concept="Cinco pétalos con el de arriba más grande, como la flor real; el punto rojo es el corazón de la flor.",
   tradeoff="La más reconocible como flor y la más amable; con pétalos finos pierde detalle a 16 px",
   svg='''<g transform="translate(50 57)">
<path class="pet" transform="rotate(0) scale(1.12)" d="M0 0C-13 -9 -15 -31 0 -45C15 -31 13 -9 0 0Z"/>
<path class="pet" transform="rotate(72) scale(.92)" d="M0 0C-13 -9 -15 -31 0 -45C15 -31 13 -9 0 0Z"/>
<path class="pet" transform="rotate(144) scale(.92)" d="M0 0C-13 -9 -15 -31 0 -45C15 -31 13 -9 0 0Z"/>
<path class="pet" transform="rotate(216) scale(.92)" d="M0 0C-13 -9 -15 -31 0 -45C15 -31 13 -9 0 0Z"/>
<path class="pet" transform="rotate(288) scale(.92)" d="M0 0C-13 -9 -15 -31 0 -45C15 -31 13 -9 0 0Z"/>
<circle class="dot" r="8.5"/></g>'''),
 "racimo": dict(file="10-logo-racimo.html", title="Racimo", concept="Tres llamas que salen de un mismo punto: el racimo de flores del ceibo, y el punto de grabación en la base.",
   tradeoff="Muy legible chico y con aire de llama; se lee menos como «flor» y más como fuego",
   svg='''<g transform="translate(50 84)">
<path class="pet" transform="rotate(-38)" d="M0 0C-12 -10 -14 -34 -3 -62C8 -42 14 -18 0 0Z"/>
<path class="pet" transform="rotate(0) scale(1.05)" d="M0 0C-12 -10 -14 -36 -1 -66C11 -40 14 -16 0 0Z"/>
<path class="pet" transform="rotate(38)" d="M0 0C-12 -10 -14 -34 -3 -62C8 -42 14 -18 0 0Z"/>
<circle class="dot" r="9" cy="-4"/></g>'''),
 "c": dict(file="11-logo-c.html", title="Pétalo en C", concept="El pétalo curvo del ceibo forma una C de Ceibo, con el punto de grabar dentro de su curva.",
   tradeoff="La más sobria y la que mejor funciona a 16 px y en gris; parece menos «flor» a primera vista",
   svg='''<path class="pet" d="M70 14C42 6 14 26 14 52C14 76 36 94 62 88C44 86 30 72 30 52C30 36 46 22 70 14Z"/>
<circle class="dot" cx="64" cy="52" r="11"/>'''),
 "c-racimo-a": dict(file="12-logo-c-racimo-a.html", title="C con racimo adentro", concept="La C del pétalo abraza un racimo de tres llamas que nace del punto de grabar: Ceibo y racimo en una sola marca.",
   tradeoff="Une lo mejor de B y C; a 16 px el racimo interior se vuelve una mancha, así que en la barra conviene una versión simplificada",
   svg='''<path class="pet" d="M70 14C42 6 14 26 14 52C14 76 36 94 62 88C44 86 30 72 30 52C30 36 46 22 70 14Z"/>
<g transform="translate(60 73) scale(.5)">
<path class="pet2" transform="rotate(-38)" d="M0 0C-12 -10 -14 -34 -3 -62C8 -42 14 -18 0 0Z"/>
<path class="pet2" transform="scale(1.05)" d="M0 0C-12 -10 -14 -36 -1 -66C11 -40 14 -16 0 0Z"/>
<path class="pet2" transform="rotate(38)" d="M0 0C-12 -10 -14 -34 -3 -62C8 -42 14 -18 0 0Z"/></g>
<circle class="dot" cx="60" cy="72" r="7.5"/>'''),
 "c-racimo-b": dict(file="13-logo-c-racimo-b.html", title="C abierta en racimo", concept="La C gira y se abre hacia arriba como un cáliz: de ella sale el racimo de tres llamas, con el punto de grabar en el centro.",
   tradeoff="Se lee como flor completa (cáliz + racimo) y es la más distintiva; es la más compleja de dibujar y de simplificar a 16 px",
   svg='''<g transform="rotate(-90 50 50) translate(0 6)"><path class="pet" d="M70 14C42 6 14 26 14 52C14 76 36 94 62 88C44 86 30 72 30 52C30 36 46 22 70 14Z"/></g>
<g transform="translate(50 62) scale(.62)">
<path class="pet2" transform="rotate(-40)" d="M0 0C-12 -10 -14 -34 -3 -62C8 -42 14 -18 0 0Z"/>
<path class="pet2" transform="scale(1.08)" d="M0 0C-12 -10 -14 -36 -1 -66C11 -40 14 -16 0 0Z"/>
<path class="pet2" transform="rotate(40)" d="M0 0C-12 -10 -14 -34 -3 -62C8 -42 14 -18 0 0Z"/></g>
<circle class="dot" cx="50" cy="64" r="8"/>'''),
 "c-ramo-a": dict(file="14-logo-c-ramo-a.html", title="Ramo de C en abanico", concept="Varias C casi pegadas, como sombras que se arrastran una tras otra desde el mismo punto inferior, formando un ramo de ceibo; el punto de grabar queda en la base.",
   tradeoff="Más compacta y con efecto de estela o sombra; las transparencias se mezclan en las zonas que se superponen, y en gris pierden contraste entre capas",
   svg='''<g transform="translate(50 90)">
<path class="pet" fill-opacity="0.35" transform="rotate(22)" d="M0 0C-30 -16 -36 -52 -9 -76C-24 -50 -17 -22 0 0Z"/>
<path class="pet" fill-opacity="0.5" transform="rotate(11)" d="M0 0C-30 -16 -36 -52 -9 -76C-24 -50 -17 -22 0 0Z"/>
<path class="pet2" fill-opacity="0.65" transform="rotate(0)" d="M0 0C-30 -16 -36 -52 -9 -76C-24 -50 -17 -22 0 0Z"/>
<path class="pet" fill-opacity="0.8" transform="rotate(-11)" d="M0 0C-30 -16 -36 -52 -9 -76C-24 -50 -17 -22 0 0Z"/>
<path class="pet2" fill-opacity="1" transform="rotate(-22)" d="M0 0C-30 -16 -36 -52 -9 -76C-24 -50 -17 -22 0 0Z"/>
<circle class="dot" r="5" cy="-1"/></g>'''),
 "c-ramo-b": dict(file="15-logo-c-ramo-b.html", title="Ramo de C simétrico", concept="Las C se abren a ambos lados desde el punto inferior, espejadas, como un ramo o una flor abierta; el punto de grabar queda en la base.",
   tradeoff="Más equilibrada y estable (parece flor/tulipán); pierde el movimiento de la versión en abanico",
   svg='''<g transform="translate(50 90)">
<path class="pet" transform="rotate(-40) scale(1 0.88)" d="M0 0C-30 -16 -36 -52 -9 -76C-24 -50 -17 -22 0 0Z"/>
<path class="pet2" transform="rotate(-20) scale(1 0.96)" d="M0 0C-30 -16 -36 -52 -9 -76C-24 -50 -17 -22 0 0Z"/>
<path class="pet2" transform="rotate(20) scale(-1 0.96)" d="M0 0C-30 -16 -36 -52 -9 -76C-24 -50 -17 -22 0 0Z"/>
<path class="pet" transform="rotate(40) scale(-1 0.88)" d="M0 0C-30 -16 -36 -52 -9 -76C-24 -50 -17 -22 0 0Z"/>
<path class="pet" transform="scale(1.04)" d="M0 0C-12 -10 -14 -36 -1 -66C11 -40 14 -16 0 0Z"/>
<circle class="dot" r="8" cy="-2"/></g>'''),
}

CSS = r"""
:root{--bg:#eceef2;--card:#fff;--text:#1d1d1f;--muted:#5c5c63;--line:#d4d4da;--gray:#8e8e93;--bar:rgba(255,255,255,.7)}
@media (prefers-color-scheme:dark){:root{--bg:#17181c;--card:#23252b;--text:#f2f2f4;--muted:#b4b4bb;--line:#3c3e46;--gray:#a1a1a8;--bar:rgba(40,42,50,.8)}}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--text);font:14px/1.5 -apple-system,"SF Pro Text","Segoe UI",system-ui,sans-serif;padding:28px}
h1{margin:0;font-size:22px}p.lead{margin:2px 0 18px;color:var(--muted);max-width:760px}
.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(300px,1fr));gap:16px;margin-bottom:16px}
.card{background:var(--card);border:1px solid var(--line);border-radius:16px;padding:18px}
.card h2{margin:0 0 10px;font-size:13px;color:var(--muted);font-weight:600;text-transform:uppercase;letter-spacing:.04em}
.row{display:flex;gap:22px;align-items:flex-end;flex-wrap:wrap}
figure{margin:0;text-align:center}figcaption{margin-top:6px;font-size:12px;color:var(--muted)}
.big svg{width:150px;height:150px}.mid svg{width:88px;height:88px}
.state-idle .pet,.state-idle .pet2,.state-idle .dot{fill:var(--gray)}
.state-rec .pet{fill:url(#ceibo)}
.state-rec .pet2{fill:url(#ceibo2)}
.state-rec .dot{fill:#d4121a;stroke:#fff;stroke-width:2.2}
.state-idle .dot{stroke:none}
.bar{display:flex;align-items:center;justify-content:flex-end;gap:14px;height:30px;border-radius:8px;padding:0 12px;background:var(--bar);border:1px solid var(--line);font-weight:500}
.bar .ic{display:inline-flex;align-items:center;gap:6px}.bar svg{width:20px;height:20px}
.bar .zoom svg{width:72px;height:72px}
.bars{display:grid;gap:10px}
.zoomrow{display:flex;gap:26px;align-items:center;margin-top:10px}
.zoomrow figure svg{width:84px;height:84px;display:block;margin:auto}
.tile{width:128px;height:128px;border-radius:29px;background:linear-gradient(160deg,#2c2f3b,#12141a);display:grid;place-items:center;box-shadow:0 10px 26px rgba(0,0,0,.35)}
.tile svg{width:92px;height:92px}.tile .pet{fill:url(#ceibo)}.tile .pet2{fill:url(#ceibo2)}.tile .dot{fill:#d4121a;stroke:#fff;stroke-width:2.2}
.small{display:flex;gap:14px;align-items:flex-end}.small svg{display:block}
.banner{border-radius:18px;overflow:hidden;background:linear-gradient(120deg,#14161d,#2a1514 70%,#3a1b12);color:#fff;display:flex;align-items:center;gap:32px;padding:34px 44px;min-height:200px;position:relative}
.banner svg.mk{width:150px;height:150px;flex:none}.banner .pet{fill:url(#ceibo)}.banner .pet2{fill:url(#ceibo2)}.banner .dot{fill:#d4121a;stroke:#fff;stroke-width:2.2}
.banner h3{margin:0;font:800 76px/1 ui-rounded,"SF Pro Rounded","Nunito","Segoe UI",system-ui,sans-serif;letter-spacing:-.02em}
.banner p{margin:10px 0 0;font-size:22px;color:#e9d6cf}
.banner .tags{margin-top:16px;display:flex;gap:10px;flex-wrap:wrap}.banner .tags span{border:1px solid rgba(255,255,255,.3);border-radius:999px;padding:3px 12px;font-size:13px;color:#f4e3dc}
.banner .ghost{position:absolute;right:-30px;bottom:-40px;width:260px;opacity:.12}.banner .ghost .pet,.banner .ghost .pet2{fill:#fff}.banner .ghost .dot{display:none}
.pal{display:flex;gap:10px;margin-top:6px}.sw{width:54px}.sw i{display:block;height:36px;border-radius:8px;border:1px solid var(--line)}.sw span{font-size:11px;color:var(--muted)}
@media (max-width:640px){.banner{flex-direction:column;align-items:flex-start;padding:24px}.banner h3{font-size:52px}}
"""

PAGE = r"""<!doctype html><html lang="es"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Ceibo — logo: @@TITLE@@</title>
<style>@@CSS@@</style></head><body>
<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>
<linearGradient id="ceibo2" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffb04a"/><stop offset=".6" stop-color="#ff6a2c"/><stop offset="1" stop-color="#e8351e"/></linearGradient>
<linearGradient id="ceibo" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ff7a3a"/><stop offset=".55" stop-color="#ec3a22"/><stop offset="1" stop-color="#b8161c"/></linearGradient></defs></svg>
<h1>Ceibo · @@TITLE@@</h1>
<p class="lead">@@CONCEPT@@ <b>Barra:</b> gris cuando no graba; a color con el punto rojo cuando graba.</p>
<div class="grid">
 <div class="card"><h2>Marca</h2><div class="row big">
  <figure class="state-rec"><svg viewBox="0 0 100 100" role="img" aria-label="Logo de Ceibo a color">@@MARK@@</svg><figcaption>Grabando · color + punto rojo</figcaption></figure>
  <figure class="state-idle"><svg viewBox="0 0 100 100" role="img" aria-label="Logo de Ceibo en gris">@@MARK@@</svg><figcaption>No grabando · gris</figcaption></figure></div></div>
 <div class="card"><h2>En la barra (tamaño real y ampliado)</h2>
  <div class="bars">
   <div class="bar"><span class="ic state-idle"><svg viewBox="0 0 100 100" aria-label="Ceibo en reposo">@@MARK@@</svg></span><span>vie 14:01</span></div>
   <div class="bar"><span class="ic state-rec"><svg viewBox="0 0 100 100" aria-label="Ceibo grabando">@@MARK@@</svg><b style="font-variant-numeric:tabular-nums">02:08</b></span><span>vie 14:03</span></div></div>
  <div class="zoomrow"><figure class="state-idle"><svg viewBox="0 0 100 100">@@MARK@@</svg><figcaption>Reposo ×4</figcaption></figure><figure class="state-rec"><svg viewBox="0 0 100 100">@@MARK@@</svg><figcaption>Grabando ×4</figcaption></figure></div></div>
 <div class="card"><h2>Ícono de la app y tamaños chicos</h2><div class="row">
  <div class="tile"><svg viewBox="0 0 100 100" role="img" aria-label="Ícono de la app">@@MARK@@</svg></div>
  <div class="small"><div class="state-rec"><svg width="32" height="32" viewBox="0 0 100 100">@@MARK@@</svg></div><div class="state-rec"><svg width="16" height="16" viewBox="0 0 100 100">@@MARK@@</svg></div><div class="state-idle"><svg width="16" height="16" viewBox="0 0 100 100">@@MARK@@</svg></div></div></div>
  <h2 style="margin-top:16px">Paleta</h2><div class="pal"><div class="sw"><i style="background:#ff7a3a"></i><span>#FF7A3A</span></div><div class="sw"><i style="background:#ec3a22"></i><span>#EC3A22</span></div><div class="sw"><i style="background:#b8161c"></i><span>#B8161C</span></div><div class="sw"><i style="background:#d4121a"></i><span>punto</span></div><div class="sw"><i style="background:#8e8e93"></i><span>gris</span></div></div></div>
</div>
<div class="banner" role="img" aria-label="Banner de Ceibo: grabador de pantalla de un clic">
 <svg class="mk" viewBox="0 0 100 100">@@MARK@@</svg>
 <div><h3>Ceibo</h3><p>Grabador de pantalla de un clic</p><div class="tags"><span>macOS</span><span>Windows</span><span>Linux</span><span>Sin cuentas · sin nube</span></div></div>
 <svg class="ghost" viewBox="0 0 100 100" aria-hidden="true">@@MARK@@</svg></div>
</body></html>
"""

out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).resolve().parent)
out.mkdir(parents=True, exist_ok=True)
for k, m in MARKS.items():
    html = PAGE
    for a, b in {"@@CSS@@": CSS, "@@TITLE@@": m["title"], "@@CONCEPT@@": m["concept"], "@@MARK@@": m["svg"]}.items():
        html = html.replace(a, b)
    (out / m["file"]).write_text(html)
    print("wrote", out / m["file"])
