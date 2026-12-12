// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const ctx = vm.createContext({});
vm.runInContext(fs.readFileSync(path.join(__dirname, '../ui/logique.js'), 'utf8') + ';this.api={fileNextIndex,fileMove,fileRemove,filePlayNext,filePlayLater,canQueueAcross,historyAdd,rankSongs,fadeSeconds,pickColors,fileLocate};', ctx);
const A = ctx.api;
const same = (a, b) => assert.equal(JSON.stringify(a), JSON.stringify(b));
const mk = (n, index = 0) => ({ queue: Array.from({ length: n }, (_, i) => 'id' + i), order: Array.from({ length: n }, (_, i) => i), index });
const ids = q => JSON.stringify(q.order.map(i => q.queue[i]));
const cur = q => q.queue[q.order[q.index]];

// suivant : fin de file, répétition
assert.equal(A.fileNextIndex(mk(3, 0), 0), 1);
assert.equal(A.fileNextIndex(mk(3, 2), 0), -1);
assert.equal(A.fileNextIndex(mk(3, 2), 2), 0);
assert.equal(A.fileNextIndex(mk(3, 0), 1), -1);
assert.equal(A.fileNextIndex(mk(0, -1), 2), -1);
assert.equal(A.fileNextIndex(mk(1, 0), 2), 0);

// déplacement : le morceau en cours reste le même quelle que soit la direction
for (const [from, to] of [[0, 3], [3, 0], [1, 2], [2, 1], [2, 4], [4, 2], [0, 4], [4, 0]]) {
  const q = mk(5, 2), before = cur(q);
  assert.equal(A.fileMove(q, from, to), true);
  assert.equal(cur(q), before, `déplacer ${from}→${to}`);
  assert.equal(q.order.length, 5);
}
const q1 = mk(5, 2); A.fileMove(q1, 0, 4); assert.equal(ids(q1), '["id1","id2","id3","id4","id0"]');
assert.equal(A.fileMove(mk(3), 1, 1), false);
assert.equal(A.fileMove(mk(3), -1, 2), false);
assert.equal(A.fileMove(mk(3), 0, 9), false);
assert.equal(A.fileMove(mk(3), 0.5, 1), false);

// retrait : jamais le morceau en cours ; la file reste cohérente
const q2 = mk(5, 2);
assert.equal(A.fileRemove(q2, 2), false);
assert.equal(A.fileRemove(q2, 0), true);
assert.equal(cur(q2), 'id2'); assert.equal(q2.queue.length, 4);
assert.equal(A.fileRemove(q2, 3), true);
assert.equal(ids(q2), '["id1","id2","id3"]'); assert.equal(cur(q2), 'id2');
assert.equal(A.fileRemove(q2, 99), false);
// file mélangée : les indices restent valides après un retrait
const sh = { queue: ['a', 'b', 'c', 'd'], order: [2, 0, 3, 1], index: 1 };
assert.equal(A.fileRemove(sh, 0), true);
assert.equal(ids(sh), '["a","d","b"]'); assert.equal(cur(sh), 'a');

// lire ensuite / plus tard
const q3 = mk(3, 1);
assert.equal(A.filePlayNext(q3, 'x'), 2);
assert.equal(ids(q3), '["id0","id1","x","id2"]'); assert.equal(cur(q3), 'id1');
A.filePlayNext(q3, 'y');
assert.equal(ids(q3), '["id0","id1","y","x","id2"]');
A.filePlayLater(q3, 'z');
assert.equal(ids(q3), '["id0","id1","y","x","id2","z"]'); assert.equal(cur(q3), 'id1');

// Apple Music et fichiers locaux ne se mélangent pas
assert.equal(A.canQueueAcross('local', 'apple', true), false);
assert.equal(A.canQueueAcross('apple', 'local', true), false);
assert.equal(A.canQueueAcross('local', 'local', true), true);
assert.equal(A.canQueueAcross('local', 'apple', false), true, 'rien en lecture : on peut lancer l\'autre source');
assert.equal(A.canQueueAcross(null, 'apple', true), true);

// historique : dédoublonné, borné, nettoyé
let h = [];
for (let i = 0; i < 150; i++) h = A.historyAdd(h, { src: 'local', id: 'l' + i, title: 't' + i, at: i });
assert.equal(h.length, 100); assert.equal(h[0].id, 'l149');
h = A.historyAdd(h, { src: 'local', id: 'l100', title: 'again', at: 1 });
assert.equal(h.length, 100); assert.equal(h[0].title, 'again'); assert.equal(h.filter(x => x.id === 'l100').length, 1);
h = A.historyAdd(h, { src: 'apple', id: 'l100', title: 'même identifiant, autre source' });
assert.equal(h.filter(x => x.id === 'l100').length, 2);
assert.equal(A.historyAdd([], { src: 'local', id: '' }).length, 0);
assert.equal(A.historyAdd(null, { id: 'a', title: 'x'.repeat(1000) })[0].title.length, 200);
assert.equal(A.historyAdd([], { id: 'a', src: 'evil' })[0].src, 'local');

// recherche commune : classement, accents, plusieurs mots
const songs = [
  { title: 'Un Été à Paris', artist: 'X', album: 'Y', local: true },
  { title: 'Paris', artist: 'Z', album: 'Q' },
  { title: 'Nuit', artist: 'Paris Combo', album: 'W' },
  { title: 'En route pour Paris', artist: 'A', album: 'B' },
  { title: 'Autre chose', artist: 'A', album: 'B' },
];
same(A.rankSongs(songs, 'paris').map(s => s.title), ['Paris', 'Un Été à Paris', 'En route pour Paris', 'Nuit']);
same(A.rankSongs(songs, 'ete paris').map(s => s.title), ['Un Été à Paris']);
same(A.rankSongs(songs, '   '), []);
same(A.rankSongs([], 'a'), []);
same(A.rankSongs([{ title: null, artist: undefined }], 'a'), []);

// durée du fondu
assert.equal(A.fadeSeconds(-5), 0); assert.equal(A.fadeSeconds(99), 12); assert.equal(A.fadeSeconds('abc'), 0);
assert.equal(A.fadeSeconds(undefined), 0); assert.equal(A.fadeSeconds(3.6), 4); assert.equal(A.fadeSeconds(null), 0);
// le fondu s'est enchaîné sur un fichier : l'interface se cale sur lui, même si la file a bougé
const q4 = mk(5, 1);
assert.equal(A.fileLocate(q4, 'id2'), 2);
assert.equal(A.fileLocate(q4, 'id0'), 0, 'répétition de toute la file : retour au début');
assert.equal(A.fileLocate(q4, 'absent'), -1);
A.fileMove(q4, 2, 4); // le suivant n'est plus id2
assert.equal(A.fileLocate(q4, 'id2'), 4);
assert.equal(A.fileLocate({ queue: [], order: [], index: -1 }, 'x'), -1);

// couleurs d'ambiance : teinte franche plutôt que moyenne grise ; images grises, unies, vides
const px = (...c) => c.flatMap(([r, g, b]) => [r, g, b, 255]);
const sky = A.pickColors(px(...Array(40).fill([20, 20, 22]), ...Array(10).fill([240, 40, 60]), ...Array(10).fill([70, 90, 150])));
assert.ok(sky[0][0] > 150 && sky[0][1] < 90, 'rouge dominant : ' + sky[0]);
assert.ok(sky[1][2] > 120, 'seconde teinte : bleu ' + sky[1]);
const grey = A.pickColors(px(...Array(50).fill([120, 120, 120])));
assert.equal(grey[0].join(), '120,120,120');
assert.equal(A.pickColors(px(...Array(20).fill([0, 0, 0]))).length, 2);
assert.equal(A.pickColors([]).length, 2);
assert.equal(A.pickColors(new Uint8ClampedArray([1, 2])).length, 2);
console.log('Queue, history, search and fade logic passed');
