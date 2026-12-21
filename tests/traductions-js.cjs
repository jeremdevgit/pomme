// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit
// Chaque texte de l'interface (trad('…') et libellés des interrupteurs des réglages) existe dans les 7 traductions.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.resolve(__dirname, '..');
const app = fs.readFileSync(path.join(root, 'ui/app.js'), 'utf8');
const unq = s => s.replace(/\\(['"])/g, '$1');
const keys = new Set();
for (const m of app.matchAll(/\btrad\(\s*(['"])((?:\\.|(?!\1).)*)\1/g)) keys.add(unq(m[2]));
// tg(état, 'attributs', 'Libellé') : interrupteurs des réglages
for (const m of app.matchAll(/\btg\([^,]+,\s*'[^']*',\s*(['"])((?:\\.|(?!\1).)*)\1\s*\)/g)) keys.add(unq(m[2]));
assert.ok(keys.size > 100, 'textes trouvés : ' + keys.size);
for (const k of ["Taille de l'interface", 'Garder le mini-lecteur au premier plan', 'Rouvrir la fenêtre à la même place et à la même taille']) assert.ok(keys.has(k), k);
// mots identiques dans certaines langues (aucune traduction nécessaire)
const same = new Set(['Album', 'Albums', 'Format', 'Radio', 'Playlist', 'Suggestions', 'Gain']);
for (const lang of ['en', 'es', 'de', 'it', 'pt', 'zh', 'ja']) {
  const window = {};
  vm.runInNewContext(fs.readFileSync(path.join(root, `ui/textes/${lang}.js`), 'utf8'), { window });
  const T = window.TEXTES[lang];
  const missing = [...keys].filter(k => !(k in T) && !same.has(k));
  assert.deepEqual(missing, [], `${lang} : textes non traduits`);
}
console.log('Translations passed (' + keys.size + ' texts)');
