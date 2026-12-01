const { test, before } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const resolver = require('../jekyll/assets/js/lpc-file-resolver.js');
const bytes = fs.readFileSync(require('node:path').join(__dirname, '../jekyll/assets/wasm/lpc-file-resolver.wasm'));

before(async () => resolver.initialize(bytes));

test('resolves the exact catalog path', () => {
  const files = { 'LPC USB/1988 - Longmont Potion Castle/Brian.mp3': 'blob:exact' };
  assert.equal(resolver.resolve(files, '1988 - Longmont Potion Castle', 'Brian.mp3'), 'blob:exact');
});

test('resolves case and Unicode punctuation differences', () => {
  const files = { "My USB/2024 – Best Before ‘24/TRACK ONE.MP3": 'blob:normalized' };
  assert.equal(resolver.resolve(files, "2024 - Best Before '24", 'Track One.mp3'), 'blob:normalized');
});

test('resolves harmless punctuation differences without guessing ambiguous files', () => {
  const files = { 'LPC USB/2001 - LPC 4/I Dont Know, Brother.mp3': 'blob:loose' };
  assert.equal(resolver.resolve(files, '2001 - LPC 4', "I Don't Know Brother.mp3"), 'blob:loose');

  files['Backup/2001 - LPC 4/I-Dont Know Brother.mp3'] = 'blob:duplicate';
  assert.equal(resolver.resolve(files, '2001 - LPC 4', "I Don't Know Brother.mp3"), null);
});

test('does not match a track from a different album', () => {
  const files = { 'LPC USB/Other Album/Brian.mp3': 'blob:wrong' };
  assert.equal(resolver.resolve(files, '1988 - Longmont Potion Castle', 'Brian.mp3'), null);
});

test('prefers an exact path even if normalized alternatives are ambiguous', () => {
  const files = {
    'LPC USB/Album/Track.mp3': 'exact',
    'Backup/album/track.mp3': 'other'
  };
  assert.equal(resolver.resolve(files, 'Album', 'Track.mp3'), 'exact');
});

test('prefers a unique normalized match over multiple loose matches', () => {
  const files = {
    'Backup/Album/Track One.mp3': 'normalized',
    'Other/Album/Track-One.mp3': 'loose',
    'Third/Album/Track_One.mp3': 'also loose'
  };
  assert.equal(resolver.resolve(files, 'album', 'track one.mp3'), 'normalized');
});

test('handles whitespace, accents, punctuation, and supplementary Unicode', () => {
  const files = { 'USB/  CAFÉ \u2014 😀  /  L\u2019ÉTÉ\t.mp3  ': 'blob:unicode' };
  assert.equal(resolver.resolve(files, "cafe - 😀", "l'été .mp3"), 'blob:unicode');
  assert.equal(resolver.normalize('  Café\u201bS  \u2014  \tFoo  '), "cafe's - foo");
});

test('handles empty maps, invalid arguments, and paths without an album', () => {
  assert.equal(resolver.resolve({}, 'Album', 'Track.mp3'), null);
  assert.equal(resolver.resolve(null, 'Album', 'Track.mp3'), null);
  assert.equal(resolver.resolve({}, '', 'Track.mp3'), null);
  assert.equal(resolver.resolve({}, 'Album', ''), null);
  assert.equal(resolver.resolve({ 'Track.mp3': 'wrong' }, 'Album', 'Track.mp3'), null);
});

test('handles nested directories and duplicate names across albums', () => {
  const files = {
    'Drive/One/Track.mp3': 'one',
    'Drive/Other/Two/Track.mp3': 'two'
  };
  assert.equal(resolver.resolve(files, 'two', 'track.mp3'), 'two');
  assert.equal(resolver.resolve(files, 'one', 'track.mp3'), 'one');
});

test('preserves falsy values and ambiguity in loose fallback', () => {
  assert.equal(resolver.resolve({ 'USB/ALBUM/FILE': '' }, 'album', 'file'), '');
  assert.equal(resolver.resolve({
    'USB/ALBUM/FILE NAME': '',
    'USB/ALBUM/FILE-NAME': 'other'
  }, 'album', 'file name'), null);
});

test('preserves JavaScript UTF-16 equality, including isolated surrogates', () => {
  const files = { 'USB/Album/\ud800.mp3': 'high', 'USB/Album/\udc00.mp3': 'low' };
  assert.equal(resolver.resolve(files, 'album', '\ud800.mp3'), 'high');
  assert.equal(resolver.resolve(files, 'album', '\udc00.mp3'), 'low');
});

test('handles large file maps and repeated calls', () => {
  const files = {};
  for (let i = 0; i < 2500; i++) files[`USB/Album ${i}/Track ${i}.mp3`] = `blob:${i}`;
  for (let i = 0; i < 5; i++) {
    assert.equal(resolver.resolve(files, 'album 2499', 'track 2499.mp3'), 'blob:2499');
    assert.equal(resolver.resolve(files, 'missing', 'track.mp3'), null);
  }
});

test('WASM results match the original resolver across varied input', () => {
  function original(files, album, filename) {
    if (!files || !album || !filename) return null;
    const exact = 'LPC USB/' + album + '/' + filename;
    if (files[exact]) return files[exact];
    const entries = Object.entries(files);
    function unique(normalizer) {
      const matches = entries.filter(([path]) => {
        const parts = path.split('/');
        return parts.length >= 2 &&
          normalizer(parts[parts.length - 2]) === normalizer(album) &&
          normalizer(parts[parts.length - 1]) === normalizer(filename);
      });
      return matches.length === 1 ? matches[0][1] : null;
    }
    return unique(resolver.normalize) ||
      unique(value => resolver.normalize(value).replace(/[^a-z0-9]/g, ''));
  }
  const albums = ['Album', 'álbum', 'Album!', 'Other', '😀', '\ud800'];
  const names = ['Track One.mp3', 'track-one.mp3', 'TRACK ONE.MP3', 'other.mp3', '😀.mp3', '\udc00.mp3'];
  let seed = 42;
  const random = max => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed % max;
  };
  for (let iteration = 0; iteration < 500; iteration++) {
    const files = {};
    for (let i = 0; i < random(12); i++) {
      files[`${i % 2 ? 'LPC USB' : 'Backup'}/${albums[random(albums.length)]}/${names[random(names.length)]}`] =
        i % 7 ? `blob:${i}` : '';
    }
    const album = albums[random(albums.length)];
    const name = names[random(names.length)];
    assert.equal(resolver.resolve(files, album, name), original(files, album, name), `case ${iteration}`);
  }
});

test('browser loader reports fetch failures and permits a retry', async () => {
  const source = fs.readFileSync(require.resolve('../jekyll/assets/js/lpc-file-resolver.js'), 'utf8');
  let requests = 0;
  const context = {
    document: { currentScript: { src: 'https://example.test/base/assets/js/lpc-file-resolver.js?v=1' } },
    URL, WebAssembly, DataView,
    fetch: async url => {
      assert.equal(url, 'https://example.test/base/assets/wasm/lpc-file-resolver.wasm?v=1');
      requests++;
      return requests === 1 ? { ok: false, status: 503 } : {
        ok: true, arrayBuffer: async () => bytes
      };
    }
  };
  vm.runInNewContext(source, context);
  await assert.rejects(context.LpcFileResolver.ready(), /503/);
  await context.LpcFileResolver.ready();
  assert.equal(context.LpcFileResolver.resolve({ 'USB/ALBUM/FILE': 'found' }, 'album', 'file'), 'found');
  assert.equal(requests, 2);
});
