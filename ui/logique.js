/* SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE */
// Logique pure (sans page ni réseau) : file d'attente des fichiers locaux, historique d'écoute,
// classement de la recherche commune, durée du fondu. Testée par tests/queue-js.cjs.
// File : { queue: [identifiants], order: [indices dans queue], index: position dans order }.

/** Position (dans order) du morceau qui suivra, ou -1 : en répétition d'un seul morceau la
 *  lecture se relance elle-même, et sans répétition la dernière position n'a pas de suivant. */
function fileNextIndex(q, repeat) {
  if (!q.order.length || q.index < 0) return -1;
  if (repeat === 1) return -1;
  if (q.index < q.order.length - 1) return q.index + 1;
  return repeat === 2 ? 0 : -1;
}

/** Position (dans order) du morceau `id` : d'abord après le morceau en cours, puis avant (répétition
 *  de toute la file) ; -1 s'il n'est pas dans la file. */
function fileLocate(q, id) {
  for (let p = q.index + 1; p < q.order.length; p++) if (q.queue[q.order[p]] === id) return p;
  for (let p = 0; p <= q.index && p < q.order.length; p++) if (q.queue[q.order[p]] === id) return p;
  return -1;
}

/** Déplace l'entrée `from` vers la position finale `to` ; le morceau en cours reste le même. */
function fileMove(q, from, to) {
  const n = q.order.length;
  if (!Number.isInteger(from) || !Number.isInteger(to) || from < 0 || from >= n || to < 0 || to >= n || from === to) return false;
  const [x] = q.order.splice(from, 1);
  q.order.splice(to, 0, x);
  if (from === q.index) q.index = to;
  else if (from < q.index && to >= q.index) q.index--;
  else if (from > q.index && to <= q.index) q.index++;
  return true;
}

/** Retire l'entrée `pos` (jamais le morceau en cours). */
function fileRemove(q, pos) {
  if (!Number.isInteger(pos) || pos < 0 || pos >= q.order.length || pos === q.index) return false;
  const [qi] = q.order.splice(pos, 1);
  q.queue.splice(qi, 1);
  for (let i = 0; i < q.order.length; i++) if (q.order[i] > qi) q.order[i]--;
  if (pos < q.index) q.index--;
  return true;
}

/** Ajoute un morceau juste après celui en cours (« Lire ensuite »). */
function filePlayNext(q, id) {
  q.queue.push(id);
  q.order.splice(Math.max(0, q.index + 1), 0, q.queue.length - 1);
  return Math.max(0, q.index + 1);
}

/** Ajoute un morceau à la fin de la file (« Lire plus tard »). */
function filePlayLater(q, id) {
  q.queue.push(id);
  q.order.push(q.queue.length - 1);
  return q.order.length - 1;
}

/** « Lire ensuite » sur un morceau d'une autre source que celle en lecture : jamais mélangé,
 *  Apple Music et les fichiers locaux ayant chacun leur lecteur. */
function canQueueAcross(playingSrc, itemSrc, isPlaying) {
  return !playingSrc || !isPlaying || playingSrc === itemSrc;
}

const HISTORY_MAX = 100;
/** Ajoute (en tête) une écoute à l'historique : un morceau déjà présent remonte, la liste est bornée. */
function historyAdd(list, e, max = HISTORY_MAX) {
  const str = (v, n) => String(v ?? '').slice(0, n);
  const entry = { src: e.src === 'apple' ? 'apple' : 'local', id: str(e.id, 120), title: str(e.title, 200), artist: str(e.artist, 200), album: str(e.album, 200), art: str(e.art, 500), at: Number(e.at) || 0 };
  if (!entry.id) return list;
  const rest = (Array.isArray(list) ? list : []).filter(x => !(x && x.src === entry.src && x.id === entry.id));
  return [entry, ...rest].slice(0, Math.max(1, max));
}

const normText = x => String(x ?? '').normalize('NFD').replace(/[̀-ͯ]/g, '').toLocaleLowerCase();
/** Classement de la recherche commune : titre qui commence par la saisie, puis mot du titre, puis
 *  titre qui contient, puis artiste ou album. Les ex æquo gardent leur ordre (Apple Music avant
 *  les fichiers locaux, comme dans la liste fournie). */
function rankSongs(items, query) {
  const terms = normText(query).trim().split(/\s+/).filter(Boolean);
  if (!terms.length) return [];
  const scored = [];
  items.forEach((it, i) => {
    const title = normText(it.title), rest = normText([it.artist, it.album].join(' '));
    let score = 0;
    for (const t of terms) {
      let s;
      if (title.startsWith(t)) s = 0;
      else if (title.split(/[\s\-–—_.,()/]+/).some(w => w.startsWith(t))) s = 1;
      else if (title.includes(t)) s = 2;
      else if (rest.includes(t)) s = 3;
      else return;
      score += s;
    }
    scored.push([score, i, it]);
  });
  scored.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  return scored.map(x => x[2]);
}

/** Durée du fondu enchaîné lue dans les réglages : entier de 0 à 12 (0 = désactivé). */
function fadeSeconds(v) {
  const n = Math.round(Number(v));
  return Number.isFinite(n) ? Math.max(0, Math.min(12, n)) : 0;
}

function hueOf(r, g, b) {
  const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min;
  if (!d) return 0;
  const h = max === r ? ((g - b) / d) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return (h * 60 + 360) % 360;
}
const hueGap = (a, b) => { const d = Math.abs(a - b) % 360; return d > 180 ? 360 - d : d; };
/** Pure : deux couleurs [r,g,b] à partir de pixels RGBA ; privilégie les teintes saturées et
 *  lumineuses, retombe sur la moyenne pour une image grise ou unie. */
function pickColors(d) {
  const px = [];
  for (let i = 0; i + 3 < d.length; i += 4) {
    const r = d[i], g = d[i + 1], b = d[i + 2], max = Math.max(r, g, b), min = Math.min(r, g, b);
    const sat = max ? (max - min) / max : 0, val = max / 255;
    px.push({ c: [r, g, b], w: sat * sat * (0.25 + val) * (val < 0.12 ? 0 : 1), h: sat < .05 ? -1 : hueOf(r, g, b) });
  }
  if (!px.length) return [[250, 45, 98], [140, 92, 255]];
  const avg = list => { const n = Math.max(1, list.length); return [0, 1, 2].map(k => Math.round(list.reduce((a, p) => a + p.c[k], 0) / n)); };
  const ranked = px.filter(p => p.w > 0.02).sort((x, y) => y.w - x.w);
  if (!ranked.length) { const m = avg(px); return [m, m.map(v => Math.round(v * .7))]; }
  const top = ranked.slice(0, Math.max(1, Math.ceil(ranked.length / 4)));
  const c1 = avg(top);
  const h1 = hueOf(...c1);
  const other = ranked.find(p => p.h >= 0 && hueGap(p.h, h1) > 40);
  return [c1, other ? other.c : c1.map(v => Math.round(v * .6))];
}
