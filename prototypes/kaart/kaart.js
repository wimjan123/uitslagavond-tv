// PROTOTYPE (wegwerp, #40). Bron van het script; ./bouw.sh bundelt dit met three.js in index.html
import * as THREE from 'three';
import { LineSegments2 } from 'three/addons/lines/LineSegments2.js';
import { LineSegmentsGeometry } from 'three/addons/lines/LineSegmentsGeometry.js';
import { LineMaterial } from 'three/addons/lines/LineMaterial.js';

const W = 1920, H = 1080, FOV = 26;
const D = window.KAARTDATA;
const OX = 155000, OY = 463000;
const $ = (s) => document.querySelector(s);

// ======================= VOORBEELDDATA (willekeurig, niet echt) =======================
function rng(a) { return () => { a |= 0; a = a + 0x6D2B79F5 | 0; let t = Math.imul(a ^ a >>> 15, 1 | a); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; }; }
const R = rng(2027);
const gauss = () => { let u = 0; while (!u) u = R(); return Math.sqrt(-2 * Math.log(u)) * Math.cos(2 * Math.PI * R()); };

const PARTIJEN = [
  { id: 'BBB', naam: 'BBB', kleur: '#94c11f' },
  { id: 'GLPVDA', naam: 'GroenLinks-PvdA', kort: 'GL-PvdA', kleur: '#c4122f' },
  { id: 'VVD', naam: 'VVD', kleur: '#1f4e9c' },
  { id: 'PVV', naam: 'PVV', kleur: '#2aa8de' },
  { id: 'CDA', naam: 'CDA', kleur: '#007b43' },
  { id: 'D66', naam: 'D66', kleur: '#4cc46a' },
  { id: 'JA21', naam: 'JA21', kleur: '#28396e' },
  { id: 'SP', naam: 'SP', kleur: '#f0502a' },
  { id: 'CU', naam: 'ChristenUnie', kort: 'CU', kleur: '#00808f' },
  { id: 'SGP', naam: 'SGP', kleur: '#f29400' },
  { id: 'PVDD', naam: 'Partij voor de Dieren', kort: 'PvdD', kleur: '#0f5a33' },
  { id: 'VOLT', naam: 'Volt', kleur: '#5b2a86' },
  { id: 'FVD', naam: 'FvD', kleur: '#8b1d1d' },
  { id: 'GB', naam: 'Groninger Belang', kort: 'Gron. Belang', kleur: '#8a5cc2', regio: 'PV20' },
  { id: 'FNP', naam: 'FNP', kleur: '#d8a800', regio: 'PV21' },
  { id: 'LB', naam: 'Lokaal Brabant', kort: 'Lok. Brabant', kleur: '#b86a1c', regio: 'PV30' },
  { id: 'LL', naam: 'Lokaal Limburg', kort: 'Lok. Limburg', kleur: '#d6338a', regio: 'PV31' },
  { id: 'OPNL', naam: 'OPNL', kleur: '#8b909b', ek: true },
];
const P = Object.fromEntries(PARTIJEN.map((p) => [p.id, p]));
const kortVan = (id) => P[id].kort || P[id].naam;
const ZETELS = { PV20: 43, PV21: 43, PV22: 43, PV23: 47, PV24: 41, PV25: 55, PV26: 49, PV27: 55, PV28: 55, PV29: 39, PV30: 55, PV31: 47 };
const INWONERS = { PV20: .59, PV21: .66, PV22: .50, PV23: 1.18, PV24: .44, PV25: 2.13, PV26: 1.39, PV27: 2.95, PV28: 3.83, PV29: .39, PV30: 2.62, PV31: 1.12 };
const BASIS = { BBB: 14, GLPVDA: 17, VVD: 13, PVV: 15, CDA: 9, D66: 8, JA21: 5, SP: 4, CU: 3, SGP: 2.5, PVDD: 3, VOLT: 2.5, FVD: 2.5, GB: 9, FNP: 8, LB: 7, LL: 8 };
const MOD = {
  PV20: { BBB: 4, GLPVDA: 5, SP: 3, VVD: -4 }, PV21: { BBB: 6, CU: 2, VVD: -4 }, PV22: { BBB: 9, PVV: 1, VVD: -3 },
  PV23: { BBB: 7, CU: 4, SGP: 1, CDA: 3, GLPVDA: -4 }, PV24: { PVV: 6, BBB: 2, CU: 2, SGP: 1 }, PV25: { BBB: 5, SGP: 3, CU: 1, CDA: 1 },
  PV26: { GLPVDA: 5, D66: 4, CU: 2, BBB: -5, PVV: -4 }, PV27: { GLPVDA: 7, D66: 3, VVD: 2, BBB: -6 }, PV28: { VVD: 3, PVV: 2, SGP: 1, BBB: -6, D66: 1 },
  PV29: { SGP: 6, PVV: 3, BBB: 2, CDA: 1 }, PV30: { CDA: 3, PVV: 3, VVD: 1 }, PV31: { PVV: 8, CDA: 5, GLPVDA: -5 },
};
const STAD = { GLPVDA: 1, D66: 1, VOLT: 1.2, PVDD: .6, BBB: -1.2, SGP: -.8, CDA: -.5, CU: -.3 };
const norm = (s) => { let t = 0; for (const k in s) t += s[k]; for (const k in s) s[k] /= t; return s; };
function dhondt(s, n) {
  const z = Object.fromEntries(Object.keys(s).map((k) => [k, 0]));
  for (let i = 0; i < n; i++) { let best = null, bv = -1; for (const k in s) { const v = s[k] / (z[k] + 1); if (v > bv) { bv = v; best = k; } } z[best]++; }
  return z;
}
const prov = {}, gem = {};
// volgorde van binnenkomen (voorbeeld): Zeeland en Limburg als laatste, zodat er bij 85% twee neutraal zijn
const volgorde = ['PV22', 'PV26', 'PV21', 'PV24', 'PV20', 'PV23', 'PV28', 'PV27', 'PV25', 'PV30', 'PV31', 'PV29'];
for (const pv of D.provincies) {
  const s = {}, s23 = {};
  for (const p of PARTIJEN) {
    if (p.ek || (p.regio && p.regio !== pv.code)) continue;
    s[p.id] = Math.max(.3, (BASIS[p.id] || 0) + (MOD[pv.code][p.id] || 0) + gauss() * 1.2);
  }
  norm(s);
  for (const k in s) s23[k] = Math.max(.002, s[k] * ({ BBB: 1.7, PVV: .55, GLPVDA: .95, VVD: 1.15, CDA: .85 }[k] || 1) * (1 + gauss() * .08));
  norm(s23);
  const n = ZETELS[pv.code];
  prov[pv.code] = { ...pv, s, s23, n, zet: dhondt(s, n), zet23: dhondt(s23, n), binnenOm: .35 + .6 * volgorde.indexOf(pv.code) / 11, gem: [] };
}
for (const g of D.gemeenten) {
  const p = prov[g.pv], u = R() * 2 - 1, s = {}, s23 = {};
  for (const k in p.s) { const ruis = gauss() * .28 + (STAD[k] || 0) * u * .5; s[k] = p.s[k] * Math.exp(ruis); s23[k] = p.s23[k] * Math.exp(ruis + gauss() * .1); }
  gem[g.code] = { ...g, s: norm(s), s23: norm(s23), binnenOm: R() };
  p.gem.push(gem[g.code]);
}
// Doorrekening Eerste Kamer (grof voorbeeld): landelijk gewogen, regionale Partijen samen als OPNL
const ekS = {};
for (const c in prov) for (const k in prov[c].s) { const id = P[k].regio ? 'OPNL' : k; ekS[id] = (ekS[id] || 0) + prov[c].s[k] * INWONERS[c]; }
const ek = { naam: 'Eerste Kamer', n: 75, zet: dhondt(norm(ekS), 75) };

// ======================= STAND (in het geheugen) =======================
const VARIANTEN = {
  A: { naam: 'Licht 3D', hoogte: 2.5, hoek: 22, draai: 0, lift: 3, kracht: .9, dim: .7, grenzen: 'zoom', labels: 'naam', legenda: 'lo', graphic: 'naast', vorm: 'halfrond', water: 'donker' },
  B: { naam: 'Schuin en dik', hoogte: 6, hoek: 44, draai: -12, lift: 7, kracht: 1, dim: .8, grenzen: 'prov', labels: 'waarde', legenda: 'boven', graphic: 'over', vorm: 'balk', water: 'zee' },
  C: { naam: 'Plat bovenaanzicht', hoogte: 0, hoek: 0, draai: 0, lift: 0, kracht: .8, dim: .6, grenzen: 'alles', labels: 'geen', legenda: 'ro', graphic: 'links', vorm: 'halfrond', water: 'licht' },
};
const S = { sp: 'NL', overgang: 'beweeg', duur: { beweeg: 1.8, fade: .8, knip: 0 }, modus: 'groot', partij: 'BBB', gemCijfers: true, binnen: .85, variant: 'A' };
const zoekVariant = new URLSearchParams(location.search).get('variant');
S.variant = VARIANTEN[zoekVariant] ? zoekVariant : 'A';
Object.assign(S, VARIANTEN[S.variant]);

// ======================= KLEUR =======================
const C = (h) => new THREE.Color(h);
const ACHTERGROND = { donker: '#0b1019', zee: '#0f2740', licht: '#c9ced6' };
const NEUTRAAL = { donker: '#3b3f48', zee: '#3d4654', licht: '#e8eaee' };
const RAMP_LAAG = { donker: '#2a2e37', zee: '#2a3443', licht: '#eef0f3' };
const WINST = '#1fa971', VERLIES = '#d9473d';
const MAXSTERK = {}, MAXWINST = {};
for (const p of PARTIJEN) {
  let a = 0, b = 0, w = 0, v = 0;
  for (const c in prov) { a = Math.max(a, prov[c].s[p.id] || 0); w = Math.max(w, Math.abs((prov[c].s[p.id] || 0) - (prov[c].s23[p.id] || 0))); }
  for (const c in gem) { b = Math.max(b, gem[c].s[p.id] || 0); v = Math.max(v, Math.abs((gem[c].s[p.id] || 0) - (gem[c].s23[p.id] || 0))); }
  MAXSTERK[p.id] = { prov: Math.ceil(a * 20) / 20, gem: Math.ceil(b * 20) / 20 };
  MAXWINST[p.id] = { prov: Math.max(1, Math.ceil(w * 100)) / 100, gem: Math.max(1, Math.ceil(v * 100)) / 100 };
}
const grootste = (s) => Object.keys(s).reduce((a, b) => (s[a] >= s[b] ? a : b));
const isBinnen = (x) => x.binnenOm <= S.binnen + 1e-9;
// Kleur van een gebied (provincie of gemeente) vóór kracht en dimmen. null = geen cijfers (neutraal).
function ruweKleur(x, niveau) {
  const bin = isBinnen(x);
  if (S.modus === 'binnen') return bin ? C(S.water === 'licht' ? '#4a5568' : '#d9dce3') : null;
  if (!bin) return null;
  if (S.modus === 'groot') return C(P[grootste(x.s)].kleur);
  const p = S.partij;
  if (!(p in x.s)) return null;
  if (S.modus === 'sterkte') {
    const t = Math.min(1, x.s[p] / MAXSTERK[p][niveau]);
    return C(RAMP_LAAG[S.water]).lerp(C(P[p].kleur), Math.pow(t, .85));
  }
  const d = (x.s[p] - x.s23[p]) / MAXWINST[p][niveau];
  return C(NEUTRAAL[S.water]).lerp(C(d >= 0 ? WINST : VERLIES), Math.min(1, Math.abs(d)));
}
function eindKleur(x, niveau, gedimd) {
  const bg = C(ACHTERGROND[S.water]), ruw = ruweKleur(x, niveau), c = C(NEUTRAAL[S.water]);
  if (ruw) c.lerp(ruw, S.kracht); else c.lerp(bg, .25);
  if (gedimd) { const grijs = (c.r + c.g + c.b) / 3; c.lerp(new THREE.Color(grijs, grijs, grijs), .65).lerp(bg, S.dim); }
  return c;
}
const focusPv = () => (S.sp.startsWith('PV') ? S.sp : null);

// ======================= SCENE =======================
const canvas = $('#cv');
const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true });
renderer.setPixelRatio(1); renderer.setSize(W, H, false);
renderer.outputColorSpace = THREE.SRGBColorSpace;
const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(FOV, W / H, 1, 8000);

const pvGroep = {}, gemMesh = {};
const matProvGrens = new LineMaterial({ color: 0xffffff, linewidth: 2.6, transparent: true, opacity: .9, worldUnits: false });
const matGemGrens = new LineMaterial({ color: 0x0a0e16, linewidth: 1.1, transparent: true, opacity: .55, worldUnits: false });
for (const m of [matProvGrens, matGemGrens]) m.resolution.set(W, H);
const gemBbox = {};

function shapesVan(delen) {
  return delen.map((ringen) => {
    const sh = new THREE.Shape(ringen[0].map(([x, y]) => new THREE.Vector2((x - OX) / 1000, (y - OY) / 1000)));
    for (const gat of ringen.slice(1)) sh.holes.push(new THREE.Path(gat.map(([x, y]) => new THREE.Vector2((x - OX) / 1000, (y - OY) / 1000))));
    return sh;
  });
}
function lijnPosities(delen, uit) {
  for (const ringen of delen) for (const r of ringen) for (let i = 0; i < r.length; i++) {
    const a = r[i], b = r[(i + 1) % r.length];
    uit.push((a[0] - OX) / 1000, 0, -(a[1] - OY) / 1000, (b[0] - OX) / 1000, 0, -(b[1] - OY) / 1000);
  }
  return uit;
}
function bouwKaart() {
  for (const pv of D.provincies) {
    const g = new THREE.Group(); g.userData.lift = 0; scene.add(g); pvGroep[pv.code] = g;
    const gemPos = [];
    for (const x of prov[pv.code].gem) {
      const geo = new THREE.ExtrudeGeometry(shapesVan(x.r), { depth: 1, bevelEnabled: false, curveSegments: 1 });
      geo.rotateX(-Math.PI / 2);
      const top = new THREE.MeshBasicMaterial({ color: 0x3b3f48 });
      const zij = new THREE.MeshBasicMaterial({ color: 0x22252b });
      const m = new THREE.Mesh(geo, [top, zij]);
      m.userData = { code: x.code, cur: new THREE.Color(0x3b3f48), doel: new THREE.Color(0x3b3f48) };
      g.add(m); gemMesh[x.code] = m;
      lijnPosities(x.r, gemPos);
      let x0 = 1e9, y0 = 1e9, x1 = -1e9, y1 = -1e9;
      for (const d of x.r) for (const [px, py] of d[0]) { x0 = Math.min(x0, px); x1 = Math.max(x1, px); y0 = Math.min(y0, py); y1 = Math.max(y1, py); }
      gemBbox[x.code] = [x0, y0, x1, y1];
    }
    const lg = new LineSegmentsGeometry().setPositions(gemPos);
    const gl = new LineSegments2(lg, matGemGrens.clone()); gl.material.resolution.set(W, H); g.add(gl); g.userData.gemLijn = gl;
    const pg = new LineSegmentsGeometry().setPositions(lijnPosities(pv.r, []));
    const pl = new LineSegments2(pg, matProvGrens.clone()); pl.material.resolution.set(W, H); g.add(pl); g.userData.provLijn = pl;
  }
}

// ======================= CAMERA EN STANDPUNTEN =======================
const NLBOX = (() => { let a = [1e9, 1e9, -1e9, -1e9]; for (const p of D.provincies) { a = [Math.min(a[0], p.bbox[0]), Math.min(a[1], p.bbox[1]), Math.max(a[2], p.bbox[2]), Math.max(a[3], p.bbox[3])]; } return a; })();
const graphicZichtbaar = () => S.graphic !== 'uit' && S.sp !== 'NL';
function rectVoor(sp) {
  if (sp === 'NL') return [.04, .05, .92, .9];
  const g = S.graphic === 'uit' ? (sp === 'NLP' ? 'naast' : 'uit') : S.graphic;
  return { naast: [.02, .06, .58, .88], links: [.40, .06, .58, .88], over: [.05, .04, .9, .6], uit: [.06, .07, .88, .86] }[g];
}
function plaats(cam, p) {
  const t = THREE.MathUtils.degToRad(p.tilt), y = THREE.MathUtils.degToRad(p.yaw);
  const dir = new THREE.Vector3(Math.sin(t) * Math.sin(y), Math.cos(t), Math.sin(t) * Math.cos(y));
  cam.up.set(-Math.sin(y), 0, -Math.cos(y));
  cam.position.set(p.tx, 0, p.tz).addScaledVector(dir, p.d);
  cam.lookAt(p.tx, 0, p.tz);
  cam.updateMatrixWorld(); cam.updateProjectionMatrix();
}
function grondOnder(cam, nx, ny, h) {
  const rc = new THREE.Raycaster(); rc.setFromCamera(new THREE.Vector2(nx, ny), cam);
  const v = new THREE.Vector3(); rc.ray.intersectPlane(new THREE.Plane(new THREE.Vector3(0, 1, 0), -h), v); return v;
}
function pas(bbox, h, rect) {
  const cam = new THREE.PerspectiveCamera(FOV, (rect[2] * W) / (rect[3] * H), 1, 8000);
  const x0 = (bbox[0] - OX) / 1000, x1 = (bbox[2] - OX) / 1000, z0 = -(bbox[3] - OY) / 1000, z1 = -(bbox[1] - OY) / 1000;
  const hoeken = []; for (const x of [x0, x1]) for (const z of [z0, z1]) for (const y of [0, h]) hoeken.push(new THREE.Vector3(x, y, z));
  const p = { tx: (x0 + x1) / 2, tz: (z0 + z1) / 2, d: 300, tilt: S.hoek, yaw: S.draai, rect };
  const marge = .9;
  for (let it = 0; it < 4; it++) {
    let lo = 5, hi = 4000;
    for (let i = 0; i < 32; i++) {
      p.d = (lo + hi) / 2; plaats(cam, p);
      let m = 0; for (const c of hoeken) { const v = c.clone().project(cam); m = Math.max(m, Math.abs(v.x), Math.abs(v.y)); }
      if (m > marge) lo = p.d; else hi = p.d;
    }
    p.d = hi; plaats(cam, p);
    let ax = 1e9, bx = -1e9, ay = 1e9, by = -1e9;
    for (const c of hoeken) { const v = c.clone().project(cam); ax = Math.min(ax, v.x); bx = Math.max(bx, v.x); ay = Math.min(ay, v.y); by = Math.max(by, v.y); }
    const a = grondOnder(cam, (ax + bx) / 2, (ay + by) / 2, h / 2), b = grondOnder(cam, 0, 0, h / 2);
    p.tx += a.x - b.x; p.tz += a.z - b.z;
  }
  return p;
}
function poseVoor(sp) {
  const h = Math.max(.05, S.hoogte);
  if (sp === 'NL' || sp === 'NLP') return pas(NLBOX, h, rectVoor(sp));
  return pas(prov[sp].bbox, h + S.lift, rectVoor(sp));
}
let pose = null, tween = null;
function zetCamera(p) {
  const rw = p.rect[2] * W, rh = p.rect[3] * H;
  camera.aspect = rw / rh;
  camera.setViewOffset(rw, rh, -p.rect[0] * W, -p.rect[1] * H, W, H);
  plaats(camera, p);
}
const ease = (t) => (t < .5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
function tussen(a, b, t) {
  const e = ease(t), l = (u, v) => u + (v - u) * e;
  const reis = Math.hypot(b.tx - a.tx, b.tz - a.tz);
  const bult = Math.min(.7, (reis / Math.max(a.d, b.d)) * .5);
  return {
    tx: l(a.tx, b.tx), tz: l(a.tz, b.tz), tilt: l(a.tilt, b.tilt), yaw: l(a.yaw, b.yaw),
    d: Math.exp(l(Math.log(a.d), Math.log(b.d))) * (1 + bult * Math.sin(Math.PI * e)),
    rect: a.rect.map((v, i) => l(v, b.rect[i])),
  };
}

// ======================= KAARTBEELD (kleuren, lift, grenzen) =======================
let snapKleur = false;
function zetKaartbeeld() {
  const f = focusPv();
  for (const c in prov) {
    const pv = prov[c], gedimd = f && f !== c;
    const perGemeente = f === c && S.gemCijfers;
    const pvKleur = eindKleur(pv, 'prov', gedimd);
    for (const x of pv.gem) {
      const m = gemMesh[x.code];
      m.userData.doel.copy(perGemeente ? eindKleur(x, 'gem', false) : pvKleur);
      if (snapKleur) m.userData.cur.copy(m.userData.doel);
    }
    const g = pvGroep[c];
    g.userData.liftDoel = f === c ? S.lift : 0;
    if (snapKleur) g.userData.lift = g.userData.liftDoel;
    const gemZien = S.grenzen === 'alles' || (S.grenzen === 'zoom' && f === c && S.gemCijfers);
    g.userData.gemLijn.visible = gemZien;
    g.userData.gemLijn.material.opacity = gedimd ? .15 : (S.water === 'licht' ? .35 : .55);
    g.userData.gemLijn.material.color.set(S.water === 'licht' ? 0xffffff : 0x0a0e16);
    g.userData.provLijn.material.opacity = gedimd ? .25 : .92;
    g.userData.provLijn.material.color.set(S.water === 'licht' ? 0x1b1f27 : 0xffffff);
    g.userData.provLijn.material.linewidth = f === c ? 3.2 : 2.4;
  }
  scene.background = C(ACHTERGROND[S.water]);
  snapKleur = false;
}
function werkMeshesBij(dt) {
  const k = 1 - Math.exp(-dt * 5);
  const h = Math.max(.02, S.hoogte);
  for (const c in pvGroep) {
    const g = pvGroep[c];
    g.userData.lift += (g.userData.liftDoel - g.userData.lift) * (1 - Math.exp(-dt * 3.5));
    g.position.y = g.userData.lift;
    g.userData.gemLijn.position.y = h + .03;
    g.userData.provLijn.position.y = h + .05;
  }
  for (const code in gemMesh) {
    const m = gemMesh[code], u = m.userData;
    u.cur.lerp(u.doel, k);
    m.material[0].color.copy(u.cur);
    m.material[1].color.copy(u.cur).multiplyScalar(.5);
    m.scale.y = h;
  }
}

// ======================= OVERLAY: labels, legenda, zetelgraphic =======================
const pct = (v, d = 0) => (v * 100).toFixed(d).replace('.', ',') + '%';
const pp = (v) => (v >= 0 ? '+' : '−') + Math.abs(v * 100).toFixed(1).replace('.', ',');
const labelEl = {};
function maakLabels() {
  const box = $('#labels');
  for (const p of D.provincies) { const el = document.createElement('div'); el.className = 'lbl'; box.appendChild(el); labelEl[p.code] = el; }
}
function waardeChip(x) {
  if (S.modus === 'binnen') return `<span class="w">${isBinnen(x) ? 'binnen' : 'nog niet binnen'}</span>`;
  if (!isBinnen(x)) return `<span class="w">nog niet binnen</span>`;
  if (S.modus === 'groot') { const g = grootste(x.s); return `<span class="w"><i style="background:${P[g].kleur}"></i>${kortVan(g)} ${x.zet ? x.zet[g] : pct(x.s[g])}</span>`; }
  const p = S.partij; if (!(p in x.s)) return `<span class="w">doet niet mee</span>`;
  if (S.modus === 'sterkte') return `<span class="w"><i style="background:${P[p].kleur}"></i>${pct(x.s[p])}</span>`;
  return `<span class="w">${pp(x.s[p] - x.s23[p])}</span>`;
}
function vulLabels() {
  const f = focusPv();
  for (const c in labelEl) {
    const el = labelEl[c];
    const zien = S.labels !== 'geen' && (!f || (f === c && !graphicZichtbaar()));
    el.style.opacity = zien ? 1 : 0;
    el.innerHTML = `${prov[c].naam}${S.labels === 'waarde' ? '<br>' + waardeChip(prov[c]) : ''}`;
    el.style.color = S.water === 'licht' && !f ? '#111' : '#fff';
    el.style.textShadow = S.water === 'licht' && !f ? '0 0 3px #fff, 0 0 10px rgba(255,255,255,.9)' : '';
  }
}
const _v = new THREE.Vector3();
function plaatsLabels() {
  const h = Math.max(.02, S.hoogte);
  for (const c in labelEl) {
    const lp = prov[c].lp;
    _v.set((lp[0] - OX) / 1000, h + pvGroep[c].userData.lift, -(lp[1] - OY) / 1000).project(camera);
    labelEl[c].style.left = ((_v.x + 1) / 2) * W + 'px';
    labelEl[c].style.top = ((1 - _v.y) / 2) * H + 'px';
  }
}
function legendaPlek() {
  let l = S.legenda;
  if (graphicZichtbaar() || S.sp === 'NLP') {
    if (S.graphic === 'naast' && l === 'ro') l = 'lo';
    if (S.graphic === 'links' && (l === 'lo' || l === 'lb')) l = 'ro';
    if (S.graphic === 'over' && (l === 'lo' || l === 'ro')) l = 'lb';
  }
  return l;
}
function vulLegenda() {
  const el = $('#leg'), plek = legendaPlek(), f = focusPv();
  el.className = 'leg ' + plek; el.style.opacity = plek === 'uit' ? 0 : 1;
  const niveau = f && S.gemCijfers ? 'gem' : 'prov';
  const waar = f ? (S.gemCijfers ? `gemeenten in ${prov[f].naam}` : prov[f].naam) : 'per provincie';
  const boven = plek === 'boven';
  let titel, sub = `Provinciale Staten 2027 · ${waar}`, body = '';
  const neutraalRij = `<div class="r"><i style="background:${NEUTRAAL[S.water]};opacity:.7"></i>Nog niet binnen</div>`;
  if (S.modus === 'groot') {
    titel = 'Grootste partij';
    const tel = {};
    const lijst = f ? (S.gemCijfers ? prov[f].gem : [prov[f]]) : Object.values(prov);
    for (const x of lijst) if (isBinnen(x)) { const g = grootste(x.s); tel[g] = (tel[g] || 0) + 1; }
    const rijen = Object.entries(tel).sort((a, b) => b[1] - a[1]);
    body = rijen.map(([k, n]) => `<div class="r"><i style="background:${P[k].kleur}"></i>${kortVan(k)}<b>${n}</b></div>`).join('') + (lijst.some((x) => !isBinnen(x)) ? neutraalRij : '');
  } else if (S.modus === 'sterkte') {
    const p = S.partij; titel = `Sterkte ${kortVan(p)}`;
    const ramp = `<div class="ramp" style="background:linear-gradient(90deg, ${RAMP_LAAG[S.water]}, ${P[p].kleur})"></div><div class="schaal"><span>0%</span><span>${pct(MAXSTERK[p][niveau])}</span></div>`;
    body = boven ? `<div class="rampw">${ramp}</div>` : ramp;
  } else if (S.modus === 'winst') {
    const p = S.partij; titel = `Winst en verlies ${kortVan(p)}`; sub = `t.o.v. Provinciale Staten 2023 · ${waar}`;
    const m = MAXWINST[p][niveau] * 100;
    const ramp = `<div class="ramp" style="background:linear-gradient(90deg, ${VERLIES}, ${NEUTRAAL[S.water]}, ${WINST})"></div><div class="schaal"><span>−${m.toFixed(0)}</span><span>0</span><span>+${m.toFixed(0)} procentpunt</span></div>`;
    body = boven ? `<div class="rampw">${ramp}</div>` : ramp;
  } else {
    titel = 'Uitslag binnen';
    const lijst = f && S.gemCijfers ? prov[f].gem : f ? [prov[f]] : Object.values(prov);
    const n = lijst.filter(isBinnen).length;
    body = `<div class="r"><i style="background:${S.water === 'licht' ? '#4a5568' : '#d9dce3'}"></i>Binnen<b>${n}</b></div><div class="r"><i style="background:${NEUTRAAL[S.water]}"></i>Nog niet binnen<b>${lijst.length - n}</b></div>`;
  }
  el.innerHTML = boven ? `<div><h4>${titel}</h4><div class="sub">${sub}</div></div><div class="rs">${body}</div>` : `<h4>${titel}</h4><div class="sub">${sub}</div>${body}`;
}
function halfrond(zet, n, maat) {
  // kies het aantal rijen waarbij de afstand langs de boog en tussen de rijen het best gelijk zijn
  const r0 = .38;
  let best = null;
  for (let rijen = 2; rijen <= 14; rijen++) {
    const radii = [...Array(rijen)].map((_, i) => r0 + ((1 - r0) * i) / (rijen - 1));
    const som = radii.reduce((a, b) => a + b, 0);
    const per = radii.map((r) => Math.round((n * r) / som));
    per[rijen - 1] += n - per.reduce((a, b) => a + b, 0);
    if (per.some((v) => v < 2)) continue;
    const radiaal = (1 - r0) / (rijen - 1), boog = Math.PI / (per[rijen - 1] - 1);
    const score = Math.abs(Math.log(boog / radiaal));
    if (!best || score < best.score) best = { score, radii, per, stap: Math.min(radiaal, boog) };
  }
  const plekken = [];
  best.radii.forEach((r, i) => { for (let k = 0; k < best.per[i]; k++) plekken.push({ a: Math.PI - (Math.PI * k) / (best.per[i] - 1), r }); });
  plekken.sort((p, q) => q.a - p.a || p.r - q.r);
  const vol = Object.entries(zet).filter(([, v]) => v > 0).sort((a, b) => b[1] - a[1]);
  const kleuren = []; for (const [k, v] of vol) for (let i = 0; i < v; i++) kleuren.push(P[k].kleur);
  const df = best.stap * .44, R0 = (maat / 2 - 6) / (1 + df), dot = R0 * df, cx = maat / 2, cy = R0 + dot + 6, hoog = cy + dot + 6;
  let s = `<svg class="hr" width="${maat}" height="${hoog.toFixed(0)}" viewBox="0 0 ${maat} ${hoog.toFixed(0)}">`;
  plekken.forEach((p, i) => { s += `<circle cx="${(cx + Math.cos(p.a) * p.r * R0).toFixed(1)}" cy="${(cy - Math.sin(p.a) * p.r * R0).toFixed(1)}" r="${dot.toFixed(1)}" fill="${kleuren[i] || '#555'}"/>`; });
  s += `<line x1="${cx}" y1="${cy - R0 - dot - 4}" x2="${cx}" y2="${cy - r0 * R0 + dot + 4}" stroke="#fff" stroke-width="2.5" stroke-dasharray="5 5" opacity=".8"/></svg>`;
  return s;
}
function zetelbalk(zet, n) {
  const vol = Object.entries(zet).filter(([, v]) => v > 0).sort((a, b) => b[1] - a[1]);
  const meer = Math.floor(n / 2) + 1;
  return `<div class="balkw"><div class="ml" style="left:${(meer / n) * 100}%">meerderheid ${meer}</div><div class="balk">${vol.map(([k, v]) => `<div style="width:${(v / n) * 100}%;background:${P[k].kleur}"></div>`).join('')}</div><div class="mt" style="left:calc(${(meer / n) * 100}% - 1px)"></div></div>`;
}
function vulGraphic() {
  const el = $('#gfx');
  const zien = graphicZichtbaar();
  el.className = 'gfx ' + (S.graphic === 'uit' ? 'naast' : S.graphic) + (zien ? '' : ' weg');
  if (!zien) return;
  const f = focusPv(), over = S.graphic === 'over';
  const x = f ? prov[f] : ek;
  const binnen = f ? isBinnen(x) : true;
  const meer = Math.floor(x.n / 2) + 1;
  const kicker = f ? 'Provinciale Staten' : 'Doorrekening';
  const kop = `<div class="kop"><div class="kicker">${kicker}</div><h2>${f ? x.naam : 'Eerste Kamer'}</h2><div class="meta">${x.n} zetels · meerderheid ${meer} <span class="vbk">VOORBEELD</span></div></div>`;
  if (!binnen) { el.innerHTML = kop + `<div class="leeg">Nog niet binnen</div>`; return; }
  const vol = Object.entries(x.zet).filter(([, v]) => v > 0).sort((a, b) => b[1] - a[1]);
  const max = over ? 8 : 9;
  const rijen = vol.slice(0, max);
  const overig = vol.slice(max).reduce((a, [, v]) => a + v, 0);
  const tabel = `<div class="tabel">${rijen.map(([k, v]) => {
    const d = f ? v - (x.zet23[k] || 0) : null;
    const em = d === null ? '<em></em>' : `<em class="${d > 0 ? 'p' : d < 0 ? 'm' : ''}">${d > 0 ? '+' + d : d < 0 ? '−' + -d : '0'}</em>`;
    return `<div class="pr"><i style="background:${P[k].kleur}"></i><span>${kortVan(k)}</span><b>${v}</b>${em}</div>`;
  }).join('')}${overig ? `<div class="pr"><i style="background:#666"></i><span>Overig</span><b>${overig}</b><em></em></div>` : ''}</div>`;
  const beeld = S.vorm === 'halfrond' ? halfrond(x.zet, x.n, over ? 500 : 560) : zetelbalk(x.zet, x.n);
  el.innerHTML = kop + beeld + tabel;
}

// ======================= OVERGANGEN =======================
let graphicTimer = null;
function verversAlles() { zetKaartbeeld(); vulLabels(); vulLegenda(); vulGraphic(); vulRegie(); }
function gaNaar(sp, hoe = S.overgang) {
  const vorige = S.sp;
  S.sp = sp;
  const doel = poseVoor(sp);
  clearTimeout(graphicTimer);
  if (hoe === 'beweeg' && pose) {
    tween = { van: { ...pose, rect: [...pose.rect] }, naar: doel, t0: performance.now(), dur: S.duur.beweeg * 1000 };
    zetKaartbeeld(); vulLabels(); vulLegenda(); vulRegie();
    $('#gfx').classList.add('weg');
    const wasZichtbaar = vorige !== 'NL' && S.graphic !== 'uit';
    graphicTimer = setTimeout(vulGraphic, S.duur.beweeg * 1000 * (wasZichtbaar ? .6 : .55));
    return;
  }
  if (hoe === 'fade') {
    $('#fadeImg').src = canvas.toDataURL('image/jpeg', .92);
    $('#fadeOv').innerHTML = $('#ov').innerHTML;
    const fl = $('#fade'); fl.style.transition = 'none'; fl.style.opacity = 1; void fl.offsetWidth;
    fl.style.transition = `opacity ${S.duur.fade}s ease-in-out`; fl.style.opacity = 0;
  }
  tween = null; pose = doel; snapKleur = true;
  verversAlles();
  const gfx = $('#gfx'); gfx.style.transition = 'none'; void gfx.offsetWidth; gfx.style.transition = '';
}

// ======================= KLIKKEN EN TIKKEN (Videowand) =======================
function inRing(r, x, y) { let c = false; for (let i = 0, j = r.length - 1; i < r.length; j = i++) { const [xi, yi] = r[i], [xj, yj] = r[j]; if ((yi > y) !== (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) c = !c; } return c; }
const inDelen = (delen, x, y) => delen.some((ringen) => ringen.reduce((c, r) => c !== inRing(r, x, y), false));
function raak(ev) {
  const rect = canvas.getBoundingClientRect();
  const nx = ((ev.clientX - rect.left) / rect.width) * 2 - 1, ny = -(((ev.clientY - rect.top) / rect.height) * 2 - 1);
  const v = grondOnder(camera, nx, ny, Math.max(.02, S.hoogte));
  const X = v.x * 1000 + OX, Y = -v.z * 1000 + OY;
  for (const p of D.provincies) {
    const b = p.bbox; if (X < b[0] || X > b[2] || Y < b[1] || Y > b[3]) continue;
    for (const g of prov[p.code].gem) { const bb = gemBbox[g.code]; if (X < bb[0] || X > bb[2] || Y < bb[1] || Y > bb[3]) continue; if (inDelen(g.r, X, Y)) return { pv: p.code, gm: g.code }; }
  }
  return null;
}
canvas.addEventListener('click', (ev) => { const h = raak(ev); gaNaar(h ? h.pv : 'NL'); });
canvas.addEventListener('mousemove', (ev) => {
  const h = raak(ev), tip = $('#tip');
  canvas.style.cursor = h ? 'pointer' : 'default';
  if (!h) { tip.style.display = 'none'; return; }
  const g = gem[h.gm], p = prov[h.pv], gg = grootste(g.s);
  tip.innerHTML = `<b>${g.naam}</b> · ${p.naam}<small>voorbeeld: grootste ${kortVan(gg)} ${pct(g.s[gg])}${isBinnen(g) ? '' : ' (gemeente nog niet binnen)'} · klik = inzoomen</small>`;
  tip.style.display = 'block'; tip.style.left = ev.clientX + 14 + 'px'; tip.style.top = ev.clientY + 14 + 'px';
});
canvas.addEventListener('mouseleave', () => { $('#tip').style.display = 'none'; });

// ======================= REGIE-PANEEL =======================
function maakRegie() {
  const grid = $('#pvgrid');
  for (const p of [...D.provincies].sort((a, b) => b.lp[1] - a.lp[1] || a.lp[0] - b.lp[0])) {
    const b = document.createElement('button'); b.className = 'knop'; b.dataset.sp = p.code; b.textContent = p.naam; grid.appendChild(b);
  }
  document.querySelectorAll('[data-sp]').forEach((b) => b.addEventListener('click', () => gaNaar(b.dataset.sp)));
  // mini-kaart zoals in het dashboard: SVG met één path per provincie
  const svg = $('#mini');
  const [x0, y0, x1, y1] = NLBOX, pad = 6000;
  svg.setAttribute('viewBox', `${x0 - pad} ${-y1 - pad} ${x1 - x0 + 2 * pad} ${y1 - y0 + 2 * pad}`);
  for (const p of D.provincies) {
    const d = p.r.map((ringen) => ringen.map((r) => 'M' + r.filter((_, i) => i % 5 === 0).map(([x, y]) => `${x} ${-y}`).join('L') + 'Z').join('')).join('');
    const el = document.createElementNS('http://www.w3.org/2000/svg', 'path');
    el.setAttribute('d', d); el.setAttribute('fill-rule', 'evenodd'); el.dataset.pv = p.code;
    el.innerHTML = `<title>${p.naam}</title>`;
    el.addEventListener('click', () => gaNaar(p.code)); svg.appendChild(el);
  }
  const chips = $('#chips');
  for (const p of PARTIJEN.filter((p) => !p.ek)) {
    const c = document.createElement('button'); c.className = 'chip'; c.dataset.p = p.id; c.innerHTML = `<i style="background:${p.kleur}"></i>${kortVan(p.id)}`;
    c.addEventListener('click', () => { S.partij = p.id; verversAlles(); }); chips.appendChild(c);
  }
  for (const [id, key] of [['#seg-overgang', 'overgang'], ['#seg-modus', 'modus']]) {
    $(id).querySelectorAll('button').forEach((b) => b.addEventListener('click', () => { S[key] = b.dataset.v; verversAlles(); }));
  }
  $('#duur').addEventListener('input', (e) => { S.duur[S.overgang] = +e.target.value; vulRegie(); });
  $('#gemCijfers').addEventListener('change', (e) => { S.gemCijfers = e.target.checked; verversAlles(); });
  $('#binnen').addEventListener('input', (e) => { S.binnen = +e.target.value; verversAlles(); });
  const opnieuwKader = ['hoogte', 'hoek', 'draai', 'lift', 'graphic'];
  for (const k of ['hoogte', 'hoek', 'draai', 'lift', 'kracht', 'dim', 'grenzen', 'labels-k', 'legenda', 'graphic', 'vorm', 'water']) {
    const key = k === 'labels-k' ? 'labels' : k;
    $('#' + k).addEventListener('input', (e) => {
      S[key] = e.target.type === 'range' ? +e.target.value : e.target.value;
      if (opnieuwKader.includes(key)) { tween = null; pose = poseVoor(S.sp); }
      verversAlles();
    });
  }
}
function vulRegie() {
  document.querySelectorAll('[data-sp]').forEach((b) => b.classList.toggle('aan', b.dataset.sp === S.sp));
  document.querySelectorAll('#seg-overgang button').forEach((b) => b.classList.toggle('aan', b.dataset.v === S.overgang));
  document.querySelectorAll('#seg-modus button').forEach((b) => b.classList.toggle('aan', b.dataset.v === S.modus));
  document.querySelectorAll('#chips .chip').forEach((b) => b.classList.toggle('aan', b.dataset.p === S.partij));
  $('#chips').style.display = S.modus === 'sterkte' || S.modus === 'winst' ? 'flex' : 'none';
  $('#modushint').textContent = { groot: 'Standaard. Elke provincie (of gemeente) in de kleur van de grootste Partij.', sterkte: 'Kies een Partij: hoe donkerder/voller, hoe groter haar aandeel.', winst: 'Kies een Partij: groen = winst, rood = verlies t.o.v. de Vergelijkingsset (PS 2023, voorbeeld).', binnen: 'Licht = uitslag binnen, donker = nog niet binnen.' }[S.modus];
  const duur = $('#duur'); duur.disabled = S.overgang === 'knip'; duur.value = S.duur[S.overgang];
  $('#duur-o').textContent = S.overgang === 'knip' ? '–' : S.duur[S.overgang].toFixed(1).replace('.', ',') + ' s';
  $('#gemCijfers').checked = S.gemCijfers;
  $('#binnen').value = S.binnen; $('#binnen-o').textContent = Math.round(S.binnen * 100) + '%';
  const fmt = { hoogte: (v) => v + ' km', hoek: (v) => v + '°', draai: (v) => v + '°', lift: (v) => v + ' km', kracht: (v) => Math.round(v * 100) + '%', dim: (v) => Math.round(v * 100) + '%' };
  for (const k in fmt) { $('#' + k).value = S[k]; $('#' + k + '-o').textContent = fmt[k](S[k]); }
  for (const k of ['grenzen', 'legenda', 'graphic', 'vorm', 'water']) $('#' + k).value = S[k];
  $('#labels-k').value = S.labels;
  document.querySelectorAll('#mini path').forEach((el) => {
    el.setAttribute('fill', '#' + eindKleur(prov[el.dataset.pv], 'prov', false).getHexString());
    el.classList.toggle('aan', el.dataset.pv === S.sp);
  });
  $('#vlabel').textContent = `${S.variant} · ${VARIANTEN[S.variant].naam}`;
}
function zetVariant(v) {
  S.variant = v; Object.assign(S, VARIANTEN[v]);
  const u = new URL(location); u.searchParams.set('variant', v); history.replaceState(null, '', u);
  tween = null; pose = poseVoor(S.sp); snapKleur = true; verversAlles();
}
const namen = Object.keys(VARIANTEN);
const stap = (d) => zetVariant(namen[(namen.indexOf(S.variant) + d + namen.length) % namen.length]);
$('#vorige').onclick = () => stap(-1); $('#volgende').onclick = () => stap(1);
addEventListener('keydown', (e) => {
  if (e.target.closest('input, textarea, select, [contenteditable]')) return;
  if (e.key === 'ArrowLeft') stap(-1);
  if (e.key === 'ArrowRight') stap(1);
  if (e.key === 'Escape') gaNaar('NL');
});

// ======================= SCHALEN EN LUS =======================
function schaal() {
  const w = $('#wrap'), s = Math.min(w.clientWidth / W, w.clientHeight / H);
  $('#frame').style.transform = `scale(${s})`;
}
addEventListener('resize', schaal);
let laatst = performance.now(), fpsN = 0, fpsT = 0, fps = 0;
function lus(nu) {
  const dt = Math.min(.1, (nu - laatst) / 1000); laatst = nu;
  if (tween) {
    const t = Math.min(1, (nu - tween.t0) / tween.dur);
    pose = tussen(tween.van, tween.naar, t);
    if (t >= 1) { pose = tween.naar; tween = null; }
  }
  zetCamera(pose);
  werkMeshesBij(dt);
  renderer.render(scene, camera);
  plaatsLabels();
  fpsN++; fpsT += dt; if (fpsT > .5) { fps = Math.round(fpsN / fpsT); fpsN = 0; fpsT = 0; schrijfStand(); }
  requestAnimationFrame(lus);
}
function schrijfStand() {
  const sp = S.sp === 'NL' ? 'Nederland totaal' : S.sp === 'NLP' ? 'Nederland + paneel' : prov[S.sp].naam;
  const modus = { groot: 'grootste Partij', sterkte: `sterkte ${kortVan(S.partij)}`, winst: `winst/verlies ${kortVan(S.partij)}`, binnen: 'binnen / nog niet' }[S.modus];
  const ov = S.overgang === 'knip' ? 'Knip' : `${S.overgang === 'beweeg' ? 'Beweeg' : 'Fade'} ${S.duur[S.overgang].toFixed(1).replace('.', ',')} s`;
  $('#state').innerHTML = `Standpunt <b>${sp}</b> · Overgang <b>${ov}</b> · Kleurmodus <b>${modus}</b> · Gemeentecijfers <b>${S.gemCijfers ? 'ja' : 'nee'}</b> · <b>${Math.round(S.binnen * 100)}%</b> binnen · ${tween ? '<b>beweegt</b> · ' : ''}${fps} fps (browser)`;
}

// start
schaal();
setTimeout(() => {
  const t0 = performance.now();
  bouwKaart(); maakLabels(); maakRegie();
  pose = poseVoor(S.sp); snapKleur = true; verversAlles();
  $('#laden').remove();
  console.log('kaart gebouwd in', Math.round(performance.now() - t0), 'ms');
  window.__S = S; window.__gaNaar = gaNaar; window.__zetVariant = zetVariant;
  requestAnimationFrame(lus);
}, 30);
