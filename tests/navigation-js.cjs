// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit
// Changement de page : collections Apple gardées entières en mémoire, grilles longues construites par lots.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const app = fs.readFileSync(path.join(__dirname, '../ui/app.js'), 'utf8');
const cut = (from, to) => { const a = app.indexOf(from), b = app.indexOf(to, a); assert.ok(a >= 0 && b > a, from); return app.slice(a, b); };
const code = cut('const uncache = ', '// ── bibliothèque locale') + cut('function fillGrid(', 'function section(');

(async () => {
  const calls = [];
  let now = 1e6;
  const ctx = vm.createContext({
    Date: { now: () => now }, URLSearchParams,
    apple: { cache: new Map(), lists: new Map() },
    // 250 pages de 100 : plus que les 150 entrées du cache des réponses
    api: async (p, opts) => {
      calls.push([p, opts]);
      const off = +(new URLSearchParams(p.split('?')[1]).get('offset') || 0);
      return { data: Array.from({ length: 100 }, (_, i) => ({ id: off + i })), meta: { total: 25000 }, next: off + 100 < 25000 ? 'x' : undefined };
    },
    requestAnimationFrame: f => setTimeout(f, 0),
  });
  vm.runInContext(code + ';this.t={apiAll,uncache,fillGrid};', ctx);
  const { apiAll, uncache, fillGrid } = ctx.t;

  let pages = 0;
  const all = await apiAll('/v1/me/library/songs?limit=100', () => { pages++; }, 30000);
  assert.equal(all.length, 25000);
  assert.ok(pages > 1, 'livrée au fur et à mesure');
  assert.equal(calls.length, 250);
  assert.ok(calls.every(([, o]) => o && o.cache === false), 'les pages ne remplissent pas le cache des réponses');
  // seconde visite : aucune requête, une seule livraison complète
  calls.length = 0; pages = 0;
  const again = await apiAll('/v1/me/library/songs?limit=100', items => { pages++; assert.equal(items.length, 25000); }, 30000);
  assert.equal(calls.length, 0); assert.equal(pages, 1); assert.equal(again.length, 25000);
  assert.ok(Object.isFrozen(again[0]), 'éléments gardés gelés');
  assert.throws(() => { 'use strict'; again[0].id = -1; });
  again.length = 0; // une vue qui modifie sa copie n'abîme pas la collection gardée
  assert.equal((await apiAll('/v1/me/library/songs?limit=100', () => { }, 30000)).length, 25000);
  // après 3 minutes (bibliothèque) ou une modification : relue
  now += 181e3;
  await apiAll('/v1/me/library/songs?limit=100', () => { }, 30000);
  assert.equal(calls.length, 250);
  calls.length = 0;
  uncache('/v1/me/library/');
  await apiAll('/v1/me/library/songs?limit=100', () => { }, 30000);
  assert.equal(calls.length, 250);
  // collection interrompue (page quittée) : rien n'est gardé
  ctx.apple.lists.clear(); calls.length = 0;
  await apiAll('/v1/me/library/albums?limit=100', () => false);
  assert.equal(ctx.apple.lists.size, 0);

  // grille : 240 cartes tout de suite, le reste par lots ; arrêt si la page a changé
  const grid = { isConnected: true, html: '', insertAdjacentHTML(_, h) { this.html += h; } };
  const items = Array.from({ length: 5000 }, (_, i) => i);
  let batches = 0;
  fillGrid(grid, items, i => `<i>${i}</i>`, () => true, () => batches++);
  assert.equal((grid.html.match(/<i>/g) || []).length, 240);
  await new Promise(r => setTimeout(r, 50));
  assert.equal((grid.html.match(/<i>/g) || []).length, 5000);
  assert.equal(batches, 5);
  let live = true; const g2 = { ...grid, html: '' };
  fillGrid(g2, items, i => `<i>${i}</i>`, () => live);
  live = false;
  await new Promise(r => setTimeout(r, 30));
  assert.equal((g2.html.match(/<i>/g) || []).length, 240);
  // Entrée / Espace : activation seulement si le focus vient du clavier
  const ka = vm.runInNewContext(cut('function keyAction(', '// ── démarrage') + ';keyAction', { keyboardFocus: false });
  const el = (tag, { tab = false, visible = true, inButton = false } = {}) => ({
    tagName: tag,
    visible,
    matches: sel => sel === '[tabindex="0"]' ? tab : false,
    closest: () => (tag === 'BUTTON' || inButton ? {} : null),
  });
  const key = (k, target) => ka({ key: k, target }, target.visible !== false);
  // clavier (Tab puis Entrée/Espace)
  assert.equal(key(' ', el('A', { tab: true })), 'click', 'lien de navigation');
  assert.equal(key('Enter', el('DIV', { tab: true })), 'click', 'carte');
  assert.equal(key(' ', el('BUTTON')), 'native', 'bouton : la touche lui appartient');
  // souris : l'élément cliqué a le focus, sans Tab → Espace reste lecture/pause
  assert.equal(key(' ', el('A', { tab: true, visible: false })), null, 'clic sur « Morceaux » puis Espace');
  assert.equal(key(' ', el('DIV', { tab: true, visible: false })), null, 'clic sur une carte puis Espace');
  assert.equal(key(' ', el('BUTTON', { visible: false })), null, 'clic sur « Suivant » puis Espace');
  assert.equal(key(' ', el('SPAN', { visible: false, inButton: true })), null, 'clic sur le bouton lecture d\'une carte');
  // autres touches et champs
  assert.equal(key('a', el('DIV', { tab: true })), null);
  assert.equal(key(' ', el('INPUT', { tab: true })), null);
  assert.equal(key(' ', { tagName: 'BODY', visible: false }), null);
  assert.equal(ka({ key: ' ', target: el('A', { tab: true }) }), null, 'par défaut : focus souris');
  console.log('Navigation passed');
})().catch(e => { console.error(e); process.exit(1); });
