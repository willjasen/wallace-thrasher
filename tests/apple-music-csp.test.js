const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');

const netlifyConfig = fs.readFileSync(
  path.join(__dirname, '..', 'netlify.toml'),
  'utf8'
);

const frameSrc = netlifyConfig.match(/;\s*frame-src\s+([^;]+);/)?.[1];

test('CSP allows only the Apple Music embed origin for third-party frames', () => {
  assert.ok(frameSrc);
  assert.deepEqual(
    frameSrc.trim().split(/\s+/),
    ["'self'", 'https://embed.music.apple.com']
  );
});

test('track iframe data uses the Apple Music origin allowed by CSP', () => {
  const data = JSON.parse(fs.readFileSync(
    path.join(__dirname, '..', 'jekyll', 'assets', 'json', 'data.json'),
    'utf8'
  ));
  const tracks = data.Albums.flatMap((album) => album.Tracks);
  const trackWithAppleMusic = tracks.find((track) => track.Apple_Music_Link);

  assert.ok(trackWithAppleMusic);
  assert.equal(
    new URL(trackWithAppleMusic.Apple_Music_Link).origin,
    'https://embed.music.apple.com'
  );
});
