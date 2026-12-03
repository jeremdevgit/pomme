// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit
// Analyse des paroles synchronisées .lrc (fonction parseLRC de ui/app.js).
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync(require('node:path').join(__dirname, '../ui/app.js'), 'utf8');
const start = source.indexOf('/** Texte LRC');
const end = source.indexOf('// ── listes virtuelles');
assert.ok(start > 0 && end > start, 'parseLRC found');
const context = vm.createContext({});
vm.runInContext(source.slice(start, end), context);
const parse = text => JSON.parse(JSON.stringify(vm.runInContext('parseLRC', context)(text)));
const plain = t => JSON.parse(JSON.stringify(vm.runInContext('plainLyrics', context)(t)));
const real = r => r.lines.filter(l => !l.gap);

let r = parse('[00:10.00]Un\n[00:12.50]Deux\n[00:15]Trois');
assert.equal(r.plain, false);
assert.deepEqual(real(r).map(l => [l.t, l.text]), [[10, 'Un'], [12.5, 'Deux'], [15, 'Trois']], 'horodatages [mm:ss.xx] et [mm:ss]');
assert.equal(real(r)[0].e, 12.5, 'fin = début de la ligne suivante');

r = parse('[00:30.00][01:00.50]Refrain\n[00:20.00]Couplet');
assert.deepEqual(real(r).map(l => [l.t, l.text]), [[20, 'Couplet'], [30, 'Refrain'], [60.5, 'Refrain']], 'plusieurs horodatages par ligne, triés');

r = parse('[offset:+500]\n[00:10.00]A\n[00:00.20]B');
assert.deepEqual(real(r).map(l => [l.t, l.text]), [[0, 'B'], [9.5, 'A']], 'offset positif : avance, jamais négatif');
r = parse('[offset:-1000]\n[00:10.00]A');
assert.equal(real(r)[0].t, 11, 'offset négatif : retarde');

r = parse('﻿[ar:Artiste]\n[ti:Titre]\n[00:01.00]Début');
assert.deepEqual(real(r).map(l => l.text), ['Début'], 'BOM UTF-8 et balises ignorés');

r = parse('[00:01.00]Ligne\n[00:03.00]\n[00:04.00]Suite');
assert.deepEqual(real(r).map(l => l.text), ['Ligne', 'Suite'], 'ligne vide non affichée');
assert.equal(real(r)[0].e, 3, 'la ligne vide termine la ligne précédente');

r = parse('[00:01.00]<00:01.00>Mot <00:01.50>à <00:02.00>mot');
assert.equal(real(r)[0].text, 'Mot à mot', 'mots horodatés réduits au texte');

r = parse('[00:01.00]a\r\n[00:02.00]b\r[00:03.00]c');
assert.equal(real(r).length, 3, 'fins de ligne CRLF, CR et LF');

r = parse('[01:02:50]Format avec deux-points');
assert.equal(real(r)[0].t, 62.5);
r = parse('[00:01.123]ms');
assert.ok(Math.abs(real(r)[0].t - 1.123) < 1e-9, 'fraction à trois chiffres');

r = parse('[00:01.00]Été 日本語 🎵 <b>&amp;</b>');
assert.equal(real(r)[0].text, 'Été 日本語 🎵 <b>&amp;</b>', 'Unicode conservé tel quel (échappé à l’affichage)');

for (const bad of ['', '   ', '\n\n', 'pas de paroles', '[00:xx]a', '[ar:x]', null, undefined, '[2:Chorus]\nLa la']) {
  const x = parse(bad);
  assert.equal(x.plain, false, 'entrée vide ou corrompue : pas de ligne');
  assert.deepEqual(x.lines, [], `aucune ligne pour ${JSON.stringify(bad)}`);
}

assert.ok(parse('[99999999999999999999:00]a').lines.every(l => Number.isFinite(l.t)), 'minutes gigantesques sans exception');
r = parse('[2:Chorus]\nParoles simples');
assert.equal(r.lines.length, 0, 'paroles simples avec [n:…] : rien d’horodaté (receive() revient aux paroles simples)');
r = plain('Un\r\nDeux\rTrois\nQuatre');
assert.deepEqual(r.lines.map(l => l.text), ['Un', 'Deux', 'Trois', 'Quatre'], 'paroles simples : CRLF, CR et LF');
assert.equal(r.plain, true);

r = parse('[offset:+99999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999]\n[00:10.00]A');
assert.equal(real(r)[0].t, 10, 'offset non fini ignoré');
r = parse('[offset:-999999999]\n[00:10.00]A');
assert.equal(real(r)[0].t, 3610, 'offset borné à ±1 h');
r = parse('[offset:999999999]\n[00:10.00]A\n[90:00]B');
assert.deepEqual(real(r).map(l => l.t), [0, 1800], 'offset borné à +1 h');

r = parse('[00:01]Je t\'aime [x2]\n[00:02]<b>[Refrain] ok');
assert.deepEqual(real(r).map(l => l.text), ['Je t\'aime [x2]', '<b>[Refrain] ok'], 'seuls les horodatages sont retirés');
assert.equal(real(parse('[00:01]a[00:02]b'))[0].text, 'ab');

r = parse('[00:20.00]Tard');
assert.deepEqual(r.lines.map(l => [l.gap === true, l.text]), [[true, '• • •'], [false, 'Tard']], 'intro instrumentale');

const big = Array.from({ length: 20000 }, (_, i) => `[${String(Math.floor(i / 60)).padStart(2, '0')}:${String(i % 60).padStart(2, '0')}.00]Ligne ${i}`).join('\n');
assert.equal(real(parse(big)).length, 20000, 'très long fichier');
console.log('LRC parser tests passed');
