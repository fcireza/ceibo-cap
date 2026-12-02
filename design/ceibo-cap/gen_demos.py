#!/usr/bin/env python3
"""Generates the three functional demos (macOS, Windows, Linux/GNOME) from design 02.

Usage: python3 design/ceibo-cap/gen_demos.py <out-dir>
Each demo is one self-contained HTML file: top bar or taskbar with the Ceibo Cap icon,
a working menu (right click or the caret), a recording timer, notifications and the
Settings window (design 02) with working Guardar / Cancelar.
"""
import json, re, sys, pathlib

here = pathlib.Path(__file__).resolve().parent
src = (here / "02-una-pagina.html").read_text()
brand = here.parent.parent / "brand" / "svg"
def _inline(name):
    t = (brand / name).read_text()
    return re.sub(r'\s(width|height)="[^"]*"', "", t, count=2)
LOGO_IDLE = _inline("menubar-idle.svg")
_rec = _inline("menubar-recording.svg")
# Gradients live in one always-rendered hidden svg: Chrome does not resolve paint servers
# that sit inside an svg that starts hidden or display:none.
GRAD_DEFS = re.search(r"<defs>.*?</defs>", _rec, re.S).group(0)
LOGO_REC = re.sub(r"<defs>.*?</defs>", "", _rec, flags=re.S)
LOGO = '<span class="logo idle">' + LOGO_IDLE + '</span><span class="logo rec">' + LOGO_REC + '</span>'
form = re.search(r'(<form id="f".*?</form>)', src, re.S).group(1)
_wm = re.search(r'(<div class="wm".*?</svg></div>)', src, re.S)
if _wm is None:
    raise SystemExit('02-una-pagina.html has no <div class="wm" ...></svg></div> watermark block; gen_demos.py copies it into the demos')
wm = _wm.group(1)
base_css = re.search(r"<style>(.*?)</style>", src, re.S).group(1)
# Keep the shared tokens and component rules of design 02, drop the page/window frame rules.
drop = (r"^body\{", r"^\.win\{", r"^\.titlebar", r"^\.dots", r"^\.title\{", r"^form\{")
base_css = "\n".join(l for l in base_css.splitlines() if not any(re.match(d, l) for d in drop))

OS = {
 "macos": dict(label="macOS", short="Mac", kbd="⌥⌘R", folder="~/Movies/Grabaciones", prefs="⌘,", quit="⌘Q",
   font='-apple-system,"SF Pro Text",system-ui,sans-serif'),
 "windows": dict(label="Windows 11", short="el equipo", kbd="Ctrl+Alt+R", folder="C:\\\\Users\\\\federico\\\\Videos\\\\Grabaciones", prefs="", quit="",
   font='"Segoe UI Variable","Segoe UI",system-ui,sans-serif'),
 "linux": dict(label="Linux · GNOME", short="el equipo", kbd="Ctrl+Alt+R", folder="/home/federico/Videos/Grabaciones", prefs="", quit="",
   font='Cantarell,"Adwaita Sans",system-ui,sans-serif'),
}

# «Cambiar…» sample folders (simulated picker): the default first; the last one simulates an unavailable folder.
FOLDERS = {
 "macos": [{"p": "~/Movies/Grabaciones"}, {"p": "~/Desktop/Clases"}, {"p": "/Volumes/USB/Grabaciones", "bad": True}],
 "windows": [{"p": "C:\\Users\\federico\\Videos\\Grabaciones"}, {"p": "C:\\Users\\Ana\\Videos\\Grabaciones"}, {"p": "E:\\Grabaciones", "bad": True}],
 "linux": [{"p": "/home/federico/Videos/Grabaciones"}, {"p": "~/Videos/Grabaciones"}, {"p": "/media/usb/Grabaciones", "bad": True}],
}

CSS = r"""
.window>.chrome,.window>form,.window>.foot{position:relative;z-index:1}.window>.wm{overflow:hidden;border-radius:inherit}
html,body{height:100%}
[hidden]{display:none!important}
body{margin:0;overflow:hidden;font:13px/1.45 @@FONT@@;color:var(--text);background:#2b3a55}
.desktop{position:relative;height:100vh;min-height:640px;background:linear-gradient(150deg,#5f86c0,#26385e 70%)}
.os-windows .desktop{background:linear-gradient(150deg,#3a78c9,#13294e 70%)}
.os-linux .desktop{background:linear-gradient(150deg,#7a4a8e,#2a1a3f 70%)}
.bar{position:absolute;left:0;right:0;display:flex;align-items:center;gap:12px;padding:0 10px;color:#fff;user-select:none}
.os-macos .bar{top:0;height:28px;background:rgba(255,255,255,.28);backdrop-filter:blur(14px);color:#10131a;justify-content:flex-end}
.os-linux .bar{top:0;height:30px;background:#0e0e10;justify-content:space-between}
.os-windows .bar{bottom:0;height:46px;background:rgba(24,26,30,.92);justify-content:flex-end;padding:0 14px}
.bar .grow{flex:1}
.tray{display:flex;align-items:center;gap:2px;background:none;border:0;border-radius:6px;padding:3px 6px;cursor:pointer;color:inherit;font:inherit}
.tray:hover{background:rgba(255,255,255,.2)}
.tray:focus-visible{outline:2px solid #fff;outline-offset:1px}
.badge{display:inline-block;width:22px;height:15px;border-radius:5px;background:currentColor;position:relative}
.badge::after{content:"";position:absolute;left:7px;top:3.5px;width:8px;height:8px;border-radius:50%;background:#fff}
.os-macos .badge::after{background:#e8e8e8}.os-macos .badge{background:#111}
.os-windows .badge::after,.os-linux .badge::after{background:#222}
.rec .badge{background:#d92d20}.rec .badge::after,.os-windows.rec .badge::after,.os-linux.rec .badge::after{background:#fff}
.timer{font-variant-numeric:tabular-nums;font-weight:600;margin-left:6px}
.logo{display:inline-flex}.logo svg{width:20px;height:20px;display:block}.logo.rec{display:none}body.rec .logo.rec{display:inline-flex}body.rec .logo.idle{display:none}
.caret{background:none;border:0;color:inherit;cursor:pointer;padding:3px 5px;border-radius:5px;opacity:.85}
.caret:hover{background:rgba(255,255,255,.2)}
.menu{position:absolute;z-index:30;min-width:268px;background:var(--win);color:var(--text);border:1px solid var(--line);border-radius:10px;padding:5px;box-shadow:0 14px 40px rgba(0,0,0,.45);list-style:none;margin:0}
.os-macos .menu{top:30px;right:60px;background:var(--menu,var(--win))}
.os-linux .menu{top:34px;right:8px;border-radius:14px}
.os-windows .menu{bottom:52px;right:10px;border-radius:8px}
.menu li{display:flex;align-items:center;gap:8px;padding:6px 10px 6px 24px;border-radius:6px;cursor:default;position:relative}
.menu li:hover,.menu li:focus-visible{background:var(--accent);color:var(--on-accent);outline:none}
.menu li.on::before{content:"✓";position:absolute;left:8px}
.menu li.head{font-weight:700}.menu li .k{margin-left:auto;color:var(--muted)}.menu li:hover .k{color:inherit}
.menu li.sub::after{content:"›";margin-left:auto;font-size:16px}
.menu hr{border:0;border-top:1px solid var(--line);margin:5px 4px}
.menu li[aria-disabled=true]{opacity:.5}.menu li[aria-disabled=true]:hover{background:none;color:inherit}
.submenu{position:absolute;left:-190px;top:-4px;width:180px;background:var(--win);color:var(--text);border:1px solid var(--line);border-radius:10px;padding:5px;box-shadow:0 14px 40px rgba(0,0,0,.45);display:none;list-style:none;margin:0}
li.sub:hover>.submenu,li.sub:focus-within>.submenu,li.sub.open>.submenu{display:block}
.submenu li{padding-left:24px}
.window{position:absolute;z-index:20;top:70px;left:50%;transform:translateX(-50%);width:540px;max-height:calc(100vh - 140px);display:flex;flex-direction:column;background:var(--win);color:var(--text);border:1px solid var(--line);border-radius:12px;box-shadow:0 24px 70px rgba(0,0,0,.5);overflow:hidden}
.os-windows .window{border-radius:8px;top:40px}
.chrome{display:flex;align-items:center;padding:10px 12px;gap:8px;border-bottom:1px solid var(--line);font-weight:600;flex:none}
.chrome .t{flex:1;text-align:center}
.os-macos .chrome .t{margin-right:52px}
.lights{display:flex;gap:8px}.lights button{width:12px;height:12px;border-radius:50%;border:0;padding:0}
.lights .c{background:#ff5f57}.lights .m{background:#febc2e}.lights .z{background:#28c840}
.wctl{display:flex;gap:2px}.wctl button{width:40px;height:28px;background:none;border:0;border-radius:6px;cursor:pointer;color:var(--text)}
.wctl button:hover{background:var(--line)}.wctl .x:hover{background:#c42b1c;color:#fff}
.gx{width:24px;height:24px;border-radius:50%;border:0;background:var(--line);cursor:pointer;color:var(--text)}
.os-windows .chrome{padding:4px 4px 4px 12px}.os-linux .chrome{justify-content:center;position:relative}.os-linux .chrome .gx{position:absolute;right:10px}
form{overflow:auto;display:grid;gap:18px;padding:12px 22px 14px}
section{display:grid;gap:6px}
.seg{display:grid;grid-template-columns:repeat(3,1fr);background:var(--bg);border:1px solid var(--line);border-radius:9px;padding:3px;gap:3px}
.seg label{text-align:center;padding:8px 6px;border-radius:7px;cursor:pointer;position:relative}
.seg input{position:absolute;opacity:0}
.seg label:has(input:checked){background:var(--panel);box-shadow:0 1px 3px rgba(0,0,0,.25);font-weight:600}
.seg label:has(input:focus-visible){outline:3px solid var(--accent)}
.foot{display:flex;align-items:center;gap:10px;padding:10px 16px;border-top:1px solid var(--line);flex:none}
.status{flex:1;display:flex;align-items:center;gap:8px;color:var(--muted)}
.status .dot{width:8px;height:8px;border-radius:50%;border:1px solid var(--line)}
.status.dirty .dot{background:#d98a00;border-color:#d98a00}.status.saved .dot{background:#1f8a3b;border-color:#1f8a3b}
.btn{background:var(--panel);border:1px solid var(--line);border-radius:7px;padding:5px 12px;cursor:pointer}
.btn.primary{background:var(--accent);border-color:var(--accent);color:var(--on-accent);font-weight:600}
.btn:disabled{opacity:.45;cursor:default}
.toasts{position:absolute;z-index:40;display:grid;gap:8px;width:330px}
.os-macos .toasts,.os-linux .toasts{top:40px;right:12px}
.os-windows .toasts{bottom:58px;right:292px}
.toast{background:var(--win);color:var(--text);border:1px solid var(--line);border-radius:12px;padding:10px 12px;box-shadow:0 10px 30px rgba(0,0,0,.4);cursor:pointer}
.toast b{display:block}.toast small{color:var(--muted)}
.toast.warn{border-left:4px solid #d98a00}
.panel{position:absolute;z-index:10;left:14px;bottom:14px;max-width:360px;background:rgba(0,0,0,.45);color:#fff;border-radius:12px;padding:12px 14px;backdrop-filter:blur(8px)}
.os-windows .panel{bottom:60px}
.panel h3{margin:0 0 6px;font-size:13px}.panel ul{margin:0 0 8px;padding-left:18px}
.panel .ctl{display:flex;gap:8px;flex-wrap:wrap;align-items:center}
.panel button,.panel select{background:rgba(255,255,255,.18);color:#fff;border:1px solid rgba(255,255,255,.3);border-radius:7px;padding:4px 10px;cursor:pointer}
.panel select option{color:#000}
.gone{position:absolute;inset:0;display:none;place-items:center;z-index:50;background:rgba(0,0,0,.35);color:#fff}
.gone.on{display:grid}.gone button{margin-top:10px}
.sr{position:absolute;left:-9999px}
@media (prefers-reduced-motion:reduce){*{transition:none!important}}
"""

SHELL = r"""<!doctype html><html lang="es"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Ceibo Cap — demo funcional (@@LABEL@@)</title>
<style>@@BASE@@
@@CSS@@</style></head><body class="os-@@OS@@">
<svg width="0" height="0" style="position:absolute" aria-hidden="true">@@GRADDEFS@@</svg>
<div class="desktop" id="desktop">
 @@BAR@@
 <ul class="menu" id="menu" role="menu" hidden aria-label="Ceibo Cap"></ul>
 <div class="window" id="win" role="dialog" aria-label="Ajustes — Ceibo Cap" hidden>
  @@WM@@
  @@CHROME@@
  @@FORM@@
  <div class="foot"><div class="status" id="status" role="status" aria-live="polite"><span class="dot" aria-hidden="true"></span><span id="msg">Sin cambios</span></div>
   <button type="button" class="btn" id="cancel" disabled>Cancelar</button><button type="button" class="btn primary" id="save" disabled>Guardar</button></div>
 </div>
 <div class="toasts" id="toasts" aria-live="polite"></div>
 <aside class="panel"><h3>Demo funcional · @@LABEL@@</h3>
  <ul><li>Clic en el ícono: graba o detiene</li><li>Clic derecho (o la flecha ▾): menú</li><li>Menú → Ajustes…, o <b>@@KBD@@</b></li></ul>
  <div class="ctl"><button id="skip" type="button">⏩ +30 min</button>@@SESSION@@<button id="reset" type="button">Reiniciar demo</button></div>
  <small id="est" style="display:block;margin-top:6px;opacity:.8">Pesos simulados (estimación de la demo, no medidos salvo «Alta» ≈10 GB/h). Disco libre simulado: 12 GB.</small></aside>
 <div class="gone" id="gone"><div>Ceibo Cap está cerrado<br><button class="btn" id="reopen" type="button">Abrir Ceibo Cap</button></div></div>
</div>
<script>
const OS='@@OS@@',KBD='@@KBD@@',FOLDER='@@FOLDER@@';
/* «Cambiar…» (every system): the demo simulates the folder picker by cycling these folders; the one marked bad is unavailable */
const FOLDERS=@@FOLDERS@@;
/* macOS only: a menu option is hidden while the permission it depends on is missing (design 04) */
const permMissing=k=>OS==='macos'&&!!document.querySelector('#perms [data-perm="'+k+'"]');
/* Windows/Linux: the window list needs a tool; while it is missing «Grabar una app» shows one disabled line (design 04) */
const reqMissing=k=>!!document.querySelector('#reqs [data-req="'+k+'"]');
const HAS_ALL_WINDOWS=new Set(['macos','windows','linux']);   /* «Todas las ventanas» is offered on every system */
let noWindows=false;   /* Windows demo: «Simular: sin ventanas / sin lista» empties the app list */
/* Empty app list in «Grabar una app», by system: the disabled line shown instead of the list, or null when the list is available */
const EMPTY_LIST={
 macos:()=>null,
 windows:()=>noWindows?'No se pudo listar ventanas':null,
 linux:()=>reqMissing('x11-utils')?'Falta xprop (paquete x11-utils)':null};
const vis=e=>getComputedStyle(e).display!=='none';
const $=s=>document.querySelector(s),$$=s=>[...document.querySelectorAll(s)];
const DEF={q:'high',res:'orig',fps:'30',codec:'H.264',aq:'Alta (48 kHz)',sys:true,mic:false,n_saved:true,n_start:false,n_disk:true,n_big:true,n_big_gb:'5 GB',login:false,updates:false,reveal:true,shortcut:KBD,folder:FOLDER};
const PRESETS={small:{res:'720',fps:'15',codec:'HEVC',aq:'Media (24 kHz)'},normal:{res:'1080',fps:'30',codec:'H.264',aq:'Alta (48 kHz)'},high:{res:'orig',fps:'30',codec:'H.264',aq:'Alta (48 kHz)'}};
const HINTS={small:'720p · 15 fps · HEVC · audio medio. El más liviano.',normal:'1080p · 30 fps · H.264 · audio alto. Equilibrado.',high:'Resolución original · 30 fps · H.264. ≈10 GB por hora (medido en tu Mac).',custom:'Personalizada: elegiste valores de video o audio a mano.'};
const KEY='ceibo-demo-'+OS;
let S=Object.assign({},DEF,JSON.parse(localStorage.getItem(KEY)||'{}'));
let target=localStorage.getItem(KEY+'-t')||'screen';
let rec=null,quit=false,session='x11';
const persist=()=>{localStorage.setItem(KEY,JSON.stringify(S));localStorage.setItem(KEY+'-t',target)};
const f=$('#f'),save=$('#save'),cancel=$('#cancel'),st=$('#status'),msg=$('#msg');
/* ---------- toasts ---------- */
function toast(title,body,opts={}){const d=document.createElement('div');d.className='toast'+(opts.warn?' warn':'');d.innerHTML='<b></b><small></small>';d.firstChild.textContent=title;d.lastChild.textContent=body||'';
 d.onclick=()=>{d.remove();if(opts.open)toast('Abriendo carpeta',FOLDER)};$('#toasts').appendChild(d);setTimeout(()=>d.remove(),opts.ms||6000);return d}
/* ---------- recording ---------- */
const fmt=s=>String(Math.floor(s/60)).padStart(2,'0')+':'+String(s%60).padStart(2,'0');
const MBS=()=>{const r={orig:1,'1080':.5,'720':.25}[S.res]||1;return 2.8*r*(Number(S.fps)/30)*(S.codec==='HEVC'?.6:1)};
const elapsed=()=>rec?Math.floor((Date.now()-rec.t0)/1000)+rec.skip:0;
const sizeGB=()=>MBS()*elapsed()/1000;
function stamp(){const d=new Date(),p=n=>String(n).padStart(2,'0');return `ceibo-${d.getFullYear()}-${p(d.getMonth()+1)}-${p(d.getDate())}_${p(d.getHours())}-${p(d.getMinutes())}-${p(d.getSeconds())}.mp4`}
function startRec(){
 if(OS==='linux'&&session==='wayland'){toast('Ceibo Cap','La captura en Wayland todavía no está disponible; iniciá sesión con X11 o esperá la próxima versión.',{warn:1});return}
 rec={t0:Date.now(),skip:0,file:stamp(),warnedDisk:false,warnedBig:false};document.body.classList.add('rec');
 if(OS==='windows'&&S.sys)toast('Aviso','No se pudo capturar el audio del sistema en Windows; se graba sin él.',{warn:1});
 if(S.n_start)toast('Grabando',target==='screen'?'Pantalla completa':'App: '+target.replace('::',' · '));
 draw()}
function stopRec(){if(!rec)return;const gb=sizeGB(),file=rec.file;rec=null;document.body.classList.remove('rec');draw();
 if(S.n_saved)toast('Grabación guardada',file+' · '+(gb>=1?gb.toFixed(1)+' GB':Math.max(1,Math.round(gb*1000))+' MB')+'. Clic para mostrarla.',{open:1})}
const toggleRec=()=>rec?stopRec():startRec();
setInterval(()=>{if(!rec)return;draw(true);
 if(S.n_disk&&!rec.warnedDisk&&12-sizeGB()<10){rec.warnedDisk=true;toast('Poco espacio en disco','Quedan '+(12-sizeGB()).toFixed(1)+' GB libres (simulado).',{warn:1})}
 const lim=parseInt(S.n_big_gb);if(S.n_big&&!rec.warnedBig&&sizeGB()>=lim){rec.warnedBig=true;toast('Archivo muy grande','La grabación ya pesa '+sizeGB().toFixed(1)+' GB.',{warn:1})}},1000);
$('#skip').onclick=()=>{if(!rec){toast('Demo','Primero empezá a grabar.');return}rec.skip+=1800;draw(true)};
/* ---------- bar ---------- */
const tray=$('#tray'),tm=$('#timer');
function draw(light){tm.textContent=rec?fmt(elapsed()):'';tray.setAttribute('aria-label',rec?'Ceibo Cap grabando '+fmt(elapsed()):'Ceibo Cap');if(!light&&!$('#menu').hidden)buildMenu()}
tray.addEventListener('click',e=>{closeMenu();toggleRec()});
tray.addEventListener('contextmenu',e=>{e.preventDefault();openMenu()});
$('#caret').addEventListener('click',e=>{e.stopPropagation();$('#menu').hidden?openMenu():closeMenu()});
let theme='auto';
function setTheme(v){theme=v;v==='auto'?document.documentElement.removeAttribute('data-theme'):document.documentElement.setAttribute('data-theme',v);document.querySelectorAll('.theme button').forEach(b=>b.setAttribute('aria-pressed',b.dataset.t===v))}
document.addEventListener('click',e=>{const b=e.target.closest('.theme button');if(b)setTheme(b.dataset.t)});
/* ---------- menu ---------- */
const menu=$('#menu');
function item(label,o={}){const li=document.createElement('li');li.setAttribute('role',o.role||'menuitem');li.tabIndex=0;li.textContent=label;if(o.on)li.classList.add('on');if(o.head)li.classList.add('head');if(o.k){const k=document.createElement('span');k.className='k';k.textContent=o.k;li.appendChild(k)}
 if(o.fn){li.onclick=()=>{closeMenu();o.fn()};li.onkeydown=e=>{if(e.key==='Enter'||e.key===' '){e.preventDefault();li.click()}}}return li}
const hr=()=>document.createElement('hr');
function upd(){const li=item('Actualizar a 0.2.0',{fn:()=>toast('Ceibo Cap','Abriendo la descarga de la versión 0.2.0')});const d=document.createElement('i');d.className='nw';d.setAttribute('role','img');d.setAttribute('aria-label','Versión nueva');li.append(d);return li}
function buildMenu(){menu.innerHTML='';
 if(rec){menu.append(item('Detener grabación  '+fmt(elapsed()),{head:1,k:S.shortcut,fn:stopRec}))}
 else{menu.append(item('Grabar pantalla completa',{head:1,k:S.shortcut,on:target==='screen',fn:()=>{target='screen';persist();startRec()}}));
  /* «Grabar una app» (design 04, same on every system): each app once; an app with several windows expands to
     one entry per window title (every system has «Todas las ventanas»). A window target is `app::title` (WIN_SEP). */
  const WIN_SEP='::',pick=id=>()=>{target=id;persist();startRec()};
  const sub=item('Grabar una app',{});sub.classList.add('sub');const ul=document.createElement('ul');ul.className='submenu';
  const empty=EMPTY_LIST[OS]();
  if(empty){const x=item(empty,{});x.tabIndex=-1;x.setAttribute('aria-disabled','true');ul.append(x)}
  else [{n:'Google Chrome',w:['Ceibo Cap · GitHub','Gmail — Bandeja de entrada']},{n:'Zoom'},{n:'Terminal'}].forEach(a=>{
   if(!a.w){ul.append(item(a.n,{on:target===a.n,fn:pick(a.n)}));return}
   const mine=target===a.n||target.startsWith(a.n+WIN_SEP);   /* the parent shows the check when any of its windows is the target */
   const li=item(a.n,{on:mine});li.classList.add('sub');const wl=document.createElement('ul');wl.className='submenu';
   if(HAS_ALL_WINDOWS.has(OS))wl.append(item('Todas las ventanas',{on:target===a.n,fn:pick(a.n)}),hr());   /* macOS (the app), Windows and Linux (the area covering its windows) */
   a.w.forEach(t=>{const id=a.n+WIN_SEP+t;wl.append(item(t,{on:target===id,fn:pick(id)}))});
   li.append(wl);ul.append(li)});
  sub.append(ul);menu.append(sub);
  const av=[];
  if(!permMissing('screen'))av.push(item('Audio del sistema',{on:S.sys,fn:()=>{S.sys=!S.sys;persist();syncForm();toast('Audio del sistema',S.sys?'Activado':'Desactivado')}}));
  if(!permMissing('microphone'))av.push(item('Micrófono',{on:S.mic,fn:()=>{S.mic=!S.mic;persist();syncForm();toast('Micrófono',S.mic?'Activado':'Desactivado')}}));
  if(av.length)menu.append(hr(),...av)}
 const look=item('Apariencia',{});look.classList.add('sub');const lul=document.createElement('ul');lul.className='submenu';
 [['light','Claro'],['auto','Auto'],['dark','Oscuro']].forEach(([v,l])=>lul.append(item(l,{on:theme===v,fn:()=>setTheme(v)})));look.append(lul);
 menu.append(hr(),item('Abrir carpeta de grabaciones',{fn:()=>toast('Abriendo carpeta',S.folder)}),look,item('Ajustes…',{k:'@@PREFS@@',fn:openWin}),...(rec?[]:[upd()]),hr(),item('Salir',{k:'@@QUIT@@',fn:()=>{if(rec)stopRec();quit=true;$('#gone').classList.add('on');$('#desktop').classList.add('quit')}}))}
function openMenu(){buildMenu();menu.hidden=false;menu.querySelector('li').focus()}
function closeMenu(){menu.hidden=true}
document.addEventListener('mousedown',e=>{if(!menu.hidden&&!menu.contains(e.target)&&!e.target.closest('.tray,.caret'))closeMenu()});
document.addEventListener('keydown',e=>{if(e.key==='Escape')closeMenu();
 if(e.code==='KeyR'&&e.ctrlKey===(OS!=='macos')&&e.altKey&&e.metaKey===(OS==='macos')&&!quit){e.preventDefault();toggleRec()}
 if(OS==='macos'&&e.metaKey&&e.key===','){e.preventDefault();openWin()}});
$('#reopen').onclick=()=>{quit=false;$('#gone').classList.remove('on')};
/* ---------- settings window ---------- */
const win=$('#win');let draft=null;
const KEYS=['sys','mic','login','reveal','n_saved','n_start','n_disk','n_big'];
function matchPreset(d){return Object.keys(PRESETS).find(k=>Object.entries(PRESETS[k]).every(([n,x])=>d[n]===x))}
function readForm(){const d=Object.assign({},S);for(const c of f.querySelectorAll('[name]')){if(c.name==='q')continue;if(c.type==='checkbox')d[c.name]=c.checked;else d[c.name]=c.value}return d}
function writeForm(d){for(const c of f.querySelectorAll('[name]')){if(c.name==='q')continue;if(c.type==='checkbox')c.checked=!!d[c.name];else if(d[c.name]!==undefined)c.value=d[c.name]}
 const m=matchPreset(d);[...f.elements.q].forEach(r=>r.checked=r.value===m);$('#hint').textContent=HINTS[m||'custom'];$('#dir').textContent=d.folder;scShow()}
const dirty=()=>JSON.stringify(draft)!==JSON.stringify(S);
function refresh(justSaved){const d=dirty();st.className='status '+(d?'dirty':justSaved?'saved':'');msg.textContent=d?'Cambios sin guardar':justSaved?'Guardado. Se aplica en la próxima grabación.':'Sin cambios';save.disabled=cancel.disabled=!d}
function syncForm(){if(win.hidden)return;draft=Object.assign({},S);writeForm(draft);refresh()}
function openWin(){win.hidden=false;draft=Object.assign({},S);writeForm(draft);refresh();win.querySelector('input,select,button').focus()}
function closeWin(){win.hidden=true}
f.addEventListener('change',e=>{if(e.target.name==='q'){Object.assign(draft,PRESETS[e.target.value])}else draft=Object.assign(draft,readForm());writeForm(draft);refresh()});
/* editable shortcut (same behavior as design 02): click, press the new combination, Esc cancels, Restablecer */
const sc=$('#sc'),scK=sc.querySelector('kbd'),scR=$('#sc-reset'),scIn=f.elements.shortcut,SC_DEF=scIn.defaultValue,scWords=SC_DEF.includes('+');
function scShow(){scK.textContent=scIn.value;sc.setAttribute('aria-label','Atajo actual '+scIn.value+'. Clic para cambiarlo');scR.hidden=scIn.value===SC_DEF}
function scStop(){sc.classList.remove('rec');document.removeEventListener('keydown',scKey,true);scShow()}
function scMods(e){return scWords?[e.ctrlKey&&'Ctrl',e.altKey&&'Alt',e.shiftKey&&'Shift',e.metaKey&&'Super'].filter(Boolean).join('+'):(e.ctrlKey?'⌃':'')+(e.altKey?'⌥':'')+(e.shiftKey?'⇧':'')+(e.metaKey?'⌘':'')}
function scKey(e){e.preventDefault();e.stopPropagation();if(e.key==='Escape'){scStop();return}
 const mods=scMods(e);
 if(['Control','Alt','Shift','Meta'].includes(e.key)){scK.textContent=mods||'Presioná las teclas…';return}
 if(!mods){scK.textContent=scWords?'Sumá Ctrl o Alt':'Sumá ⌘, ⌥ o ⌃';return}
 const k=e.code.startsWith('Key')?e.code.slice(3):e.code.startsWith('Digit')?e.code.slice(5):e.key.length===1?e.key.toUpperCase():e.key;
 scIn.value=mods+(scWords?'+':'')+k;scStop();scIn.dispatchEvent(new Event('change',{bubbles:true}))}
sc.addEventListener('click',()=>{if(sc.classList.contains('rec'))return;sc.classList.add('rec');scK.textContent='Presioná las teclas…';document.addEventListener('keydown',scKey,true)});
sc.addEventListener('blur',()=>{if(sc.classList.contains('rec'))scStop()});
scR.addEventListener('click',()=>{scIn.value=SC_DEF;scShow();scIn.dispatchEvent(new Event('change',{bubbles:true}))});
save.onclick=()=>{S=Object.assign({},draft);persist();refresh(true)};
cancel.onclick=()=>{draft=Object.assign({},S);writeForm(draft);refresh()};
$('#choose').onclick=()=>{const i=FOLDERS.findIndex(x=>x.p===draft.folder),n=FOLDERS[(i+1)%FOLDERS.length];
 if(n.bad){draft.folder=FOLDER;toast('Carpeta no disponible','La carpeta elegida no está disponible; se usa '+FOLDER+'.',{warn:1})}   /* same wording as the macOS app (RecApp+Capture.swift) */
 else draft.folder=n.p;writeForm(draft);refresh()};
@@WINBTNS@@
$('#reset').onclick=()=>{localStorage.removeItem(KEY);localStorage.removeItem(KEY+'-t');location.reload()};
/* ---------- OS specific ---------- */
@@SESSIONJS@@
if(OS==='windows'){$('#sysnote').hidden=false}
const clk=()=>{const d=new Date();return d.toLocaleTimeString('es',{hour:'2-digit',minute:'2-digit'})};$$('.clock').forEach(e=>e.textContent=clk());
draw();
/* ---------- preset states for screenshots and self test ---------- */
const hash=location.hash.slice(1);
if(hash==='menu')openMenu();
if(hash==='settings')openWin();
if(hash==='recording'){startRec();rec.skip=125;draw()}
if(hash==='recording-menu'){startRec();rec.skip=125;draw();openMenu()}
if(hash==='showcase'){setTheme('light');document.querySelector('.panel').hidden=true;startRec();rec.skip=125;draw();openWin();openMenu()}
/* README images: idle menu (Grabar una app only exists while not recording) with the app submenu and Chrome's windows expanded, plus Settings */
if(hash==='showcase-apps'){setTheme('light');document.querySelector('.panel').hidden=true;openWin();if(OS==='macos'){win.style.top='150px';win.style.maxHeight='calc(100vh - 175px)'}/* lower, so the open submenus do not hide the «Faltan permisos» heading */openMenu();menu.querySelector('li').blur();
 const sub=[...menu.children].find(x=>x.textContent.startsWith('Grabar una app'));sub.classList.add('open');sub.querySelector('li.sub')?.classList.add('open')}
if(hash==='selftest'){(async()=>{const out=[],ok=(c,m)=>out.push((c?'ok ':'FAIL ')+m);
 try{ok(!vis(win)&&!vis(menu),'window and menu start hidden');tray.click();ok(!!rec,'click on the icon starts recording');ok(document.body.classList.contains('rec'),'icon turns red');
  rec.skip=3600*3;draw();ok(sizeGB()>1,'size grows with time');stopRec();ok(!rec,'click stops recording');
  ok($$('#toasts .toast').some(t=>/guardada/.test(t.textContent)),'saved notification');
  tray.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true}));ok(vis(menu),'right click opens the menu');
  const labels=[...menu.children].filter(x=>x.tagName==='LI').map(x=>x.firstChild.textContent.trim());
  ok(labels[0]==='Grabar pantalla completa'&&labels.includes('Ajustes…')&&labels.at(-1)==='Salir'&&labels.includes('Abrir carpeta de grabaciones'),'menu items: '+labels.join(' | '));
  /* «Grabar una app» (idle menu): the app with several windows lists one entry per window; «Todas las ventanas» exists on macOS, Windows and Linux */
  const appsLi=[...menu.children].find(x=>x.textContent.startsWith('Grabar una app')),chromeLi=appsLi&&[...appsLi.querySelectorAll('li.sub')].find(x=>x.firstChild.textContent==='Google Chrome');
  const winLabels=chromeLi?[...chromeLi.querySelectorAll(':scope > .submenu > li')].map(x=>x.textContent.trim()):[];
  if(OS!=='linux'){ok(winLabels.includes('Gmail — Bandeja de entrada')&&winLabels.includes('Ceibo Cap · GitHub'),'Chrome lists each window by title: '+winLabels.join(' | '));
   ok(winLabels.includes('Todas las ventanas')===HAS_ALL_WINDOWS.has(OS),'«Todas las ventanas» present on macOS, Windows and Linux (here: '+OS+')')}
  /* macOS: Audio del sistema and Micrófono stay out of the menu while their permission is missing; never hidden on Windows/Linux */
  const menuHas=l=>{buildMenu();return [...menu.children].some(x=>x.tagName==='LI'&&x.firstChild.textContent.trim()===l)};
  if(OS==='macos')ok(!menuHas('Audio del sistema')&&!menuHas('Micrófono'),'macOS: menu hides Audio del sistema and Micrófono while their permissions are missing');
  else ok(menuHas('Audio del sistema')&&menuHas('Micrófono'),OS+': menu always shows Audio del sistema and Micrófono');
  /* «Faltan requisitos» (Windows and Linux): no buttons, hides no setting; Linux without x11-utils shows one disabled line in «Grabar una app» */
  const reqIds=$$('#reqs [data-req]').filter(r=>!r.hidden).map(r=>r.dataset.req);
  if(OS==='macos')ok(!$('#reqs'),'no requirements block on macOS');
  else{ok($('#reqs h2').textContent==='Faltan requisitos'&&reqIds.join()===(OS==='windows'?'ffmpeg':'ffmpeg,x11-utils')&&!$$('#reqs button').length,OS+': Faltan requisitos rows '+reqIds.join(', ')+', no buttons');
   ok(!$$('[data-needs]').length,OS+': the requirements block hides no setting')}
  if(OS==='linux'){const al=[...menu.children].find(x=>x.textContent.startsWith('Grabar una app'));
   ok([...al.querySelectorAll('li')].map(x=>x.textContent+'|'+x.getAttribute('aria-disabled')).join()==='Falta xprop (paquete x11-utils)|true','Linux without x11-utils: one disabled line «Falta xprop (paquete x11-utils)»');
   session='wayland';$('#sess').value='wayland';$('#sess').dispatchEvent(new Event('change'));ok(!$('#reqs [data-req=x11]').hidden,'Linux on Wayland: «Sesión X11» row appears');
   $('#sess').value='x11';$('#sess').dispatchEvent(new Event('change'));
   $('#instreq').click();ok($('#reqs').hidden,'Linux: block disappears when nothing is missing');
   buildMenu();const al2=[...menu.children].find(x=>x.textContent.startsWith('Grabar una app'));ok([...al2.querySelectorAll('li.sub')].some(x=>x.firstChild.textContent==='Google Chrome'),'Linux with x11-utils: the window list is back')}
  if(OS==='windows'){const alw=()=>{buildMenu();return [...[...menu.children].find(x=>x.textContent.startsWith('Grabar una app')).querySelectorAll('li')].map(x=>x.textContent+'|'+x.getAttribute('aria-disabled'))};
   ok(!alw().some(t=>t.startsWith('No se pudo listar ventanas')),'Windows: no «No se pudo listar ventanas» line while the list is available');
   $('#nowin').click();ok(alw().join()==='No se pudo listar ventanas|true','Windows simulated without a window list: one disabled line «No se pudo listar ventanas»');
   $('#nowin').click();ok(!alw().some(t=>t.startsWith('No se pudo listar ventanas'))&&alw().some(t=>t.startsWith('Google Chrome')),'Windows: the list comes back when the simulation is turned off');
   $('#instreq').click();ok($('#reqs').hidden,'Windows: block disappears when nothing is missing')}
  closeMenu();
  [...menu.children].find(x=>x.textContent.startsWith('Ajustes')).click();ok(vis(win),'Ajustes… opens the window');
  ok(save.disabled,'Guardar disabled without changes');
  const r=f.querySelector('input[name=q][value=small]');r.checked=true;r.dispatchEvent(new Event('change',{bubbles:true}));
  ok(!save.disabled&&/sin guardar/.test(msg.textContent),'change enables Guardar');ok(f.elements.res.value==='720'&&f.elements.codec.value==='HEVC','Pequeña sets video values');
  f.elements.fps.value='60';f.elements.fps.dispatchEvent(new Event('change',{bubbles:true}));ok(/Personalizada/.test($('#hint').textContent),'manual value marks Personalizada');
  cancel.click();ok(S.res==='orig'&&f.elements.res.value==='orig','Cancelar reverts');
  r.checked=true;r.dispatchEvent(new Event('change',{bubbles:true}));save.click();ok(S.res==='720'&&/Guardado/.test(msg.textContent),'Guardar persists');
  ok(JSON.parse(localStorage.getItem(KEY)).res==='720','saved to storage');
  /* «Faltan permisos» exists only on macOS: three rows, the dependent settings stay hidden until each permission is granted */
  const permRows=$$('#perms [data-perm]');
  if(OS==='macos'){ok(permRows.length===3&&$$('[data-needs]').length>0&&$$('[data-needs]').every(e=>e.hidden),'macOS: 3 missing permissions, dependent settings hidden');
   ok(['#h-s','#h-v','#h-q'].every(h=>!$(h).getClientRects().length),'macOS: Sonido, Video and Calidad hidden until the screen permission is granted');
   permRows.find(r=>r.dataset.perm==='screen').querySelector('button').click();
   ok(menuHas('Audio del sistema')&&!menuHas('Micrófono'),'macOS: granting screen brings Audio del sistema back to the menu; Micrófono waits for its permission');
   ok(['#h-s','#h-v','#h-q'].every(h=>$(h).getClientRects().length>0)&&$('[data-needs=microphone]').hidden&&$('[name=mic]').closest('[data-needs]').hidden,'macOS: granting screen shows Sonido, Video and Calidad; Micrófono stays hidden until its own permission');
   permRows.forEach(r=>{if(r.isConnected)r.querySelector('button').click()});   /* the screen row was clicked above and removed from the DOM: skip it */
   ok($$('#perms [data-perm]').length===0&&$('#perms').hidden&&$$('[data-needs]').every(e=>!e.hidden),'macOS: granting the permissions clears the block and shows the dependent settings');
   ok(menuHas('Audio del sistema')&&menuHas('Micrófono'),'macOS: with every permission the menu shows Audio del sistema and Micrófono');closeMenu()}
  else ok(!$('#perms')&&permRows.length===0,'no permissions block on '+OS);
  /* «Guardar en» + «Cambiar…» enabled on every system: cycles sample folders; the unavailable one falls back to the default with a notice */
  const ch=$('#choose');ok(ch&&ch.tagName==='BUTTON'&&!ch.disabled,OS+': Cambiar… is an enabled button');
  ch.click();ok($('#dir').textContent===FOLDERS[1].p&&!save.disabled,'Cambiar… picks the next folder: '+$('#dir').textContent);
  ch.click();ok($('#dir').textContent===FOLDER&&$$('#toasts .toast').some(t=>t.textContent==='Carpeta no disponibleLa carpeta elegida no está disponible; se usa '+FOLDER+'.'),'unavailable folder: default folder and notice');
  cancel.click();
  closeWin();ok(!vis(win),'window closes');
  if(OS==='windows'){tray.click();ok($$('#toasts .toast').some(t=>/No se pudo capturar el audio del sistema en Windows/.test(t.textContent)),'Windows warns about system audio');stopRec()}
  if(OS==='linux'){session='wayland';tray.click();ok(!rec&&$$('#toasts .toast').some(t=>/Wayland/.test(t.textContent)),'Wayland blocks recording with a clear message');session='x11'}
 }catch(e){ok(false,'exception '+e)}
 localStorage.removeItem(KEY);localStorage.removeItem(KEY+'-t');document.body.dataset.selftest=out.join('\n');})()}
</script></body></html>
"""

def build(os_id):
    c = OS[os_id]
    if os_id == "macos":
        bar = '<header class="bar"><span aria-hidden="true">Ceibo Cap</span><span class="grow"></span><button class="tray" id="tray" aria-label="Ceibo Cap" type="button">' + LOGO + '<span class="timer" id="timer"></span></button><button class="caret" id="caret" aria-label="Abrir menú" aria-haspopup="menu" type="button">▾</button><span class="clock" aria-hidden="true"></span></header>'
        chrome = '<div class="chrome"><div class="lights"><button class="c" id="wc" aria-label="Cerrar" type="button"></button><button class="m" aria-label="Minimizar" type="button"></button><button class="z" aria-label="Zoom" type="button"></button></div><div class="t">Ajustes — Ceibo Cap</div></div>'
        winbtns = "$('#wc').onclick=closeWin;"
    elif os_id == "windows":
        bar = '<header class="bar"><span aria-hidden="true">⌃</span><button class="tray" id="tray" aria-label="Ceibo Cap" type="button">' + LOGO + '<span class="timer" id="timer"></span></button><button class="caret" id="caret" aria-label="Abrir menú" aria-haspopup="menu" type="button">▴</button><span class="clock" aria-hidden="true"></span></header>'
        chrome = '<div class="chrome"><div class="t" style="text-align:left">Ajustes — Ceibo Cap</div><div class="wctl"><button aria-label="Minimizar" type="button">–</button><button aria-label="Maximizar" type="button">□</button><button class="x" id="wc" aria-label="Cerrar" type="button">✕</button></div></div>'
        winbtns = "$('#wc').onclick=closeWin;"
    else:
        bar = '<header class="bar"><span aria-hidden="true">Actividades</span><span class="clock" aria-hidden="true"></span><span style="display:flex;gap:6px;align-items:center"><button class="tray" id="tray" aria-label="Ceibo Cap" type="button">' + LOGO + '<span class="timer" id="timer"></span></button><button class="caret" id="caret" aria-label="Abrir menú" aria-haspopup="menu" type="button">▾</button><span aria-hidden="true">⏻</span></span></header>'
        chrome = '<div class="chrome"><div class="t">Ajustes — Ceibo Cap</div><button class="gx" id="wc" aria-label="Cerrar" type="button">✕</button></div>'
        winbtns = "$('#wc').onclick=closeWin;"
    f2 = form
    if os_id != "macos":
        # Windows and Linux ask for no OS permission: nothing depends on a missing one and there is no notice.
        f2, needs = re.subn(r' data-needs="[a-z]+" hidden', '', f2)
        assert needs == 5, f'expected 5 data-needs attributes (Calidad, Sonido, Video, Micrófono row, Notificaciones section) in design 02, found {needs}'
        f2 = re.sub(r'<section class="perms".*?</section>\n', '', f2, flags=re.S)
    f2 = f2.replace('Lo que suena en la Mac (reuniones, videos)', 'Lo que suena en la Mac (reuniones, videos)' if os_id == 'macos' else 'Lo que suena en el equipo (reuniones, videos)')
    f2 = re.sub(r'<kbd>[^<]*</kbd>', '<kbd>' + c['kbd'] + '</kbd>', f2)
    # The editable shortcut (design 02) keeps its default in a hidden field: it must match the system's default.
    f2 = f2.replace('name="shortcut" value="⌥⌘R"', 'name="shortcut" value="' + c['kbd'] + '"').replace('Atajo actual ⌥⌘R.', 'Atajo actual ' + c['kbd'] + '.')
    f2 = f2.replace('<small>~/Movies/Grabaciones</small>', '<small id="dir"></small>')
    f2 = f2.replace('<button type="button" class="btn">Cambiar…</button>', '<button type="button" class="btn" id="choose">Cambiar…</button>')
    f2 = f2.replace('<p class="muted" id="hint"></p>', '<p class="muted" id="hint"></p>')
    f2 = f2.replace('<span>Audio del sistema<small>', '<span>Audio del sistema <em id="sysnote" hidden class="muted" style="font-style:normal">· No disponible todavía en Windows</em><small>') if os_id == 'windows' else f2.replace('<span>Audio del sistema<small>', '<span>Audio del sistema<em id="sysnote" hidden></em><small>')
    if os_id != "macos":
        f2 = f2.replace('<span>Falta un permiso<small>Siempre se avisa, con un botón para abrir Ajustes del Sistema</small></span>', '<span>Falta ffmpeg<small>Siempre se avisa, con las instrucciones para instalarlo</small></span>')
        # «Faltan requisitos» (simulated, like the macOS permissions): Windows misses ffmpeg; Linux misses ffmpeg and x11-utils;
        # «Sesión X11» appears only when the demo session is switched to Wayland. The system tags of design 02 are dropped.
        f2 = re.sub(r'<em class="os">[^<]*</em>', '', f2)
        for k in (("x11-utils", "x11") if os_id == "windows" else ()):
            f2, n = re.subn(r'\s*<div class="row" data-req="' + k + r'">.*?</div>', '', f2, flags=re.S)
            assert n == 1, f'design 02 has no data-req="{k}" row'
        if os_id == "linux":
            f2 = f2.replace('<div class="row" data-req="x11">', '<div class="row" data-req="x11" hidden>')
    else:
        f2, n = re.subn(r'\s*<!-- Faltan requisitos.*?-->\s*<section class="perms reqs".*?</section>', '', f2, flags=re.S)
        assert n == 1, 'design 02 has no «Faltan requisitos» block'
    f2 = f2.replace(' autocomplete="off"', ' autocomplete="off" onsubmit="return false"')
    f2 = f2.replace('onsubmit="return false">', 'onsubmit="return false"><p class="muted" style="text-align:center;margin:0;font-size:12px">Versión 0.1.0 · <span class="newv">0.2.0 disponible<i class="nw" role="img" aria-label="Versión nueva"></i></span></p>', 1)
    if os_id == "linux":
        session = '<label style="display:flex;gap:6px;align-items:center">Sesión <select id="sess"><option value="x11">X11</option><option value="wayland">Wayland</option></select></label>'
        session += '<button id="instreq" type="button">Simular: requisitos instalados</button>'
        sessjs = ("const syncReqs=()=>{const w=$('#reqs [data-req=\"x11\"]');if(w)w.hidden=session!=='wayland';$('#reqs').hidden=!$$('#reqs [data-req]').some(r=>!r.hidden)};"
                  "$('#sess').onchange=e=>{session=e.target.value;syncReqs();toast('Sesión',session==='wayland'?'Wayland: la captura todavía no está disponible':'X11: la captura funciona')};"
                  "$('#instreq').onclick=()=>{$$('#reqs [data-req=\"ffmpeg\"],#reqs [data-req=\"x11-utils\"]').forEach(r=>r.remove());syncReqs();if(!menu.hidden)buildMenu();toast('Demo','ffmpeg y x11-utils instalados (simulado)')};")
    elif os_id == "macos":
        # «Faltan permisos» (simulated, same as design 02): Abrir Ajustes grants the permission, its row goes away and the dependent settings appear.
        session = ""
        sessjs = "$$('#perms [data-perm]').forEach(r=>r.querySelector('button').addEventListener('click',()=>{const k=r.dataset.perm;r.remove();$$('[data-needs=\"'+k+'\"]').forEach(e=>e.hidden=false);if(!$('#perms [data-perm]'))$('#perms').hidden=true;toast('Ajustes del Sistema','Permiso dado (simulado)')}));"
    else:
        session = '<button id="instreq" type="button">Simular: ffmpeg instalado</button>'
        session += '<button id="nowin" type="button" aria-pressed="false">Simular: sin ventanas / sin lista</button>'
        sessjs = ("$('#instreq').onclick=()=>{$$('#reqs [data-req]').forEach(r=>r.remove());$('#reqs').hidden=true;toast('Demo','ffmpeg instalado (simulado)')};"
                  "$('#nowin').onclick=e=>{noWindows=!noWindows;e.currentTarget.setAttribute('aria-pressed',String(noWindows));if(!menu.hidden)buildMenu();toast('Demo',noWindows?'Lista de ventanas vacía (simulado)':'Lista de ventanas disponible (simulado)')};")
    html = SHELL
    for k, v in {"@@BASE@@": base_css, "@@CSS@@": CSS.replace("@@FONT@@", c["font"]), "@@OS@@": os_id, "@@LABEL@@": c["label"],
                 "@@BAR@@": bar, "@@WM@@": wm, "@@CHROME@@": chrome, "@@FORM@@": f2, "@@KBD@@": c["kbd"], "@@FOLDER@@": c["folder"], "@@FOLDERS@@": json.dumps(FOLDERS[os_id], ensure_ascii=False),
                 "@@PREFS@@": c["prefs"], "@@QUIT@@": c["quit"], "@@SESSION@@": session, "@@SESSIONJS@@": sessjs, "@@WINBTNS@@": winbtns, "@@GRADDEFS@@": GRAD_DEFS}.items():
        html = html.replace(k, v)
    return html

out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).resolve().parent)
out.mkdir(parents=True, exist_ok=True)
for n, os_id in (("06-demo-macos.html", "macos"), ("07-demo-windows.html", "windows"), ("08-demo-linux.html", "linux")):
    (out / n).write_text(build(os_id))
    print("wrote", out / n)
