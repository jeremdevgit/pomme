// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit
// La fenêtre des raccourcis : chaque libellé et chaque nom de touche existent dans les 7 traductions.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.resolve(__dirname, '..');
const app = fs.readFileSync(path.join(root, 'ui/app.js'), 'utf8');
const start = app.indexOf('const shortcuts = {'), from = app.indexOf('list: [', start);
const list = vm.runInNewContext('(' + app.slice(from + 6, from + app.slice(from).search(/\],\s*open\(\)/) + 1) + ')');
assert.ok(list.length >= 8);
for (const lang of ['en', 'es', 'de', 'it', 'pt', 'zh', 'ja']) {
  const window = {};
  vm.runInNewContext(fs.readFileSync(path.join(root, `ui/textes/${lang}.js`), 'utf8'), { window });
  const T = window.TEXTES[lang];
  for (const [keys, label] of list) {
    assert.ok(T[label], `${lang}: libellé « ${label} » non traduit`);
    // seuls les noms de touches en toutes lettres se traduisent (les symboles et lettres restent tels quels)
    for (const tok of keys.split(/\s{2}\/\s{2}|\s\+\s/)) if (/^\p{L}{2,}$/u.test(tok)) assert.ok(T[tok], `${lang}: touche « ${tok} » non traduite`);
  }
}
console.log('Shortcut translations passed');
