// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync(require('node:path').join(__dirname, '../ui/app.js'), 'utf8');
const els = {}, sent = [], notices = [];
const el = id => els[id] || (els[id] = { hidden: true, textContent: '', disabled: false, style: { setProperty() {} } });
const context = vm.createContext({
  $: s => el(s), native: (c, d) => sent.push([c, d]), toast: m => notices.push(m),
  trad: (s, v) => s.replace(/\{(\w+)\}/g, (m, k) => (v && k in v ? v[k] : m)),
});
const start = source.indexOf('const updater =');
vm.runInContext(source.slice(start, source.indexOf('\n$(\'#ub-install\').onclick', start)) + ';this.updater = updater;', context);
const u = context.updater;
// version proposée : bandeau visible, nouveautés en texte brut
u.recv({ state: 'available', version: '0.6.0', notes: '<img src=x onerror=alert(1)>' });
assert.equal(el('#update-bar').hidden, false);
assert.equal(el('#ub-notes').textContent, '<img src=x onerror=alert(1)>');
// « Plus tard » masque la version jusqu'au prochain lancement
u.postpone();
assert.equal(el('#update-bar').hidden, true);
u.recv({ state: 'available', version: '0.6.0', notes: '' });
assert.equal(el('#update-bar').hidden, true);
// mais une recherche manuelle la réaffiche
u.check();
assert.equal(JSON.stringify(sent.at(-1)), '["update.check",{"manual":true}]');
u.recv({ state: 'available', version: '0.6.0', notes: '' });
assert.equal(el('#update-bar').hidden, false);
// erreurs silencieuses sans clic manuel ni installation
u.bar(false); notices.length = 0;
u.recv({ state: 'error', reason: 'network' });
assert.equal(notices.length, 0);
u.check(); u.recv({ state: 'error', reason: 'network' });
assert.equal(notices.length, 1);
u.check(); u.recv({ state: 'uptodate' });
assert.equal(notices.at(-1), 'Pomme est à jour.');
u.install();
assert.equal(sent.at(-1)[0], 'update.install');
// installation déjà en cours : message au lieu du silence
notices.length = 0;
u.recv({ state: 'busy' });
assert.equal(notices.length, 1);
// échec de la mise à jour précédente : bandeau avec lien vers la version, sans bouton Installer
u.recv({ state: 'failed' });
assert.equal(el('#update-bar').hidden, false);
assert.equal(el('#ub-title').textContent, "La mise à jour n'a pas pu être installée.");
assert.equal(el('#ub-install').hidden, true);
assert.equal(el('#ub-release').hidden, false);
el('#ub-release').onclick();
assert.equal(JSON.stringify(sent.at(-1)), '["openExternal",{"url":"https://github.com/jeremdevgit/pomme/releases/latest"}]');
console.log('Update banner regressions passed');
