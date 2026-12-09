'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const { handler } = require('../netlify/functions/github-oauth-callback');
const { handler: startHandler } = require('../netlify/functions/github-oauth-start');
const { signPayload, STATE_COOKIE, SESSION_COOKIE, verifySignedPayload } = require('../netlify/functions/oauth-session');

const OAUTH_SECRET = 'test-oauth-secret';

function configureOAuth(t) {
  const keys = ['GITHUB_CLIENT_ID', 'GITHUB_CLIENT_SECRET', 'GITHUB_OAUTH_SECRET', 'URL'];
  const originals = Object.fromEntries(keys.map(key => [key, process.env[key]]));
  const originalFetch = global.fetch;
  t.after(() => {
    for (const [key, value] of Object.entries(originals)) {
      if (value === undefined) delete process.env[key]; else process.env[key] = value;
    }
    global.fetch = originalFetch;
  });
  process.env.GITHUB_CLIENT_ID = 'test-client-id';
  process.env.GITHUB_CLIENT_SECRET = 'test-client-secret';
  process.env.GITHUB_OAUTH_SECRET = OAUTH_SECRET;
  process.env.URL = 'https://wallace.example';
}

function stateCookie({ nonce = 'state-nonce', verifier = 'pkce-verifier', returnUrl = '/track/test', exp = Date.now() + 600_000 } = {}) {
  return signPayload(OAUTH_SECRET, { nonce, verifier, returnUrl, exp });
}

function callbackEvent({ code = 'oauth-code', nonce = 'state-nonce', cookie = stateCookie({ nonce }) } = {}) {
  return {
    headers: { cookie: `${STATE_COOKIE}=${encodeURIComponent(cookie)}` },
    queryStringParameters: { code, state: nonce },
  };
}

test('OAuth start creates a short-lived browser-bound state cookie and PKCE challenge', async (t) => {
  configureOAuth(t);
  const response = await startHandler({
    headers: { host: 'wallace.example' },
    queryStringParameters: { returnUrl: '/tracks/test?album=a&track=b' },
  });

  assert.equal(response.statusCode, 302);
  const authorize = new URL(response.headers.Location);
  assert.equal(authorize.searchParams.get('client_id'), 'test-client-id');
  assert.equal(authorize.searchParams.get('redirect_uri'), 'https://wallace.example/.netlify/functions/github-oauth-callback');
  assert.equal(authorize.searchParams.get('code_challenge_method'), 'S256');
  assert.ok(authorize.searchParams.get('code_challenge'));

  const cookie = response.headers['Set-Cookie'];
  assert.match(cookie, /HttpOnly/);
  assert.match(cookie, /Secure/);
  assert.match(cookie, /SameSite=Lax/);
  const stateValue = cookie.match(/wt-oauth-state=([^;]+)/)[1];
  const state = verifySignedPayload(OAUTH_SECRET, decodeURIComponent(stateValue));
  assert.equal(state.nonce, authorize.searchParams.get('state'));
  assert.equal(state.returnUrl, '/tracks/test?album=a&track=b');
  assert.ok(state.verifier);
  assert.equal(
    crypto.createHash('sha256').update(state.verifier).digest('base64url'),
    authorize.searchParams.get('code_challenge')
  );
  assert.ok(state.exp > Date.now());
  assert.ok(state.exp <= Date.now() + 10 * 60 * 1000);
});

test('redirects with an HttpOnly session cookie after successful PKCE OAuth', async (t) => {
  configureOAuth(t);
  const requests = [];
  global.fetch = async (url, options) => {
    requests.push({ url, options });
    if (url === 'https://github.com/login/oauth/access_token') {
      return { json: async () => ({ access_token: 'contributor-token' }) };
    }
    if (url === 'https://api.github.com/user') {
      return { json: async () => ({
        login: 'contributor',
        name: 'Contributor',
        avatar_url: 'https://avatars.example/contributor.png',
      }) };
    }
    throw new Error(`Unexpected request: ${url}`);
  };

  const before = Date.now();
  const response = await handler(callbackEvent());
  const after = Date.now();

  assert.equal(response.statusCode, 302);
  assert.equal(response.headers.Location, '/track/test');
  assert.equal(requests.length, 2);
  assert.equal(requests[0].options.method, 'POST');
  const exchange = JSON.parse(requests[0].options.body);
  assert.equal(exchange.code, 'oauth-code');
  assert.equal(exchange.code_verifier, 'pkce-verifier');
  assert.equal(exchange.redirect_uri, 'https://wallace.example/.netlify/functions/github-oauth-callback');
  assert.equal(requests[1].options.headers.Authorization, 'Bearer contributor-token');

  const setCookie = response.headers['Set-Cookie'];
  assert.match(setCookie, /wt-session=/);
  assert.match(setCookie, /HttpOnly/);
  assert.match(setCookie, /Secure/);
  assert.match(setCookie, /SameSite=Lax/);
  assert.match(setCookie, /Max-Age=/);
  const sessionCookie = setCookie.match(/wt-session=([^;]+)/)[1];
  const identity = verifySignedPayload(OAUTH_SECRET, decodeURIComponent(sessionCookie));
  assert.equal(identity.login, 'contributor');
  assert.ok(identity.exp >= before + 4 * 60 * 60 * 1000);
  assert.ok(identity.exp <= after + 4 * 60 * 60 * 1000);

  const encKey = Buffer.from(crypto.hkdfSync(
    'sha256',
    Buffer.from(OAUTH_SECRET, 'utf8'),
    Buffer.from('wt-oauth-v1', 'utf8'),
    Buffer.from('encrypt', 'utf8'),
    32
  ));
  const [ivHex, encryptedHex, tagHex] = identity.token_enc.split(':');
  const decipher = crypto.createDecipheriv('aes-256-gcm', encKey, Buffer.from(ivHex, 'hex'));
  decipher.setAuthTag(Buffer.from(tagHex, 'hex'));
  assert.equal(Buffer.concat([decipher.update(Buffer.from(encryptedHex, 'hex')), decipher.final()]).toString('utf8'), 'contributor-token');
});

test('rejects missing, mismatched, expired, and cleared state before exchange', async (t) => {
  configureOAuth(t);
  let fetchCount = 0;
  global.fetch = async () => { fetchCount += 1; };

  const missingCookie = await handler({ headers: {}, queryStringParameters: { code: 'x', state: 'x' } });
  assert.equal(missingCookie.headers.Location, '/?wt-auth-error=invalid_state');

  const mismatch = await handler(callbackEvent({ nonce: 'state-nonce', cookie: stateCookie({ nonce: 'different-nonce' }) }));
  assert.equal(mismatch.headers.Location, '/?wt-auth-error=invalid_state');

  const expired = await handler(callbackEvent({ cookie: stateCookie({ exp: Date.now() - 1 }) }));
  assert.equal(expired.headers.Location, '/?wt-auth-error=invalid_state');

  const clearedCookie = await handler({
    headers: { cookie: `${STATE_COOKIE}=;` },
    queryStringParameters: { code: 'x', state: 'state-nonce' },
  });
  assert.equal(clearedCookie.headers.Location, '/?wt-auth-error=invalid_state');
  assert.equal(fetchCount, 0);
});

test('uses safe same-origin fallback and never exchanges code for unsafe state', async (t) => {
  configureOAuth(t);
  let fetchCount = 0;
  global.fetch = async () => { fetchCount += 1; };

  const unsafe = await handler(callbackEvent({
    code: null,
    cookie: stateCookie({ returnUrl: 'https://evil.example/track/test' }),
  }));
  assert.equal(unsafe.headers.Location, '/?wt-auth-error=no_code');
  assert.equal(fetchCount, 0);

  const externalOrigin = await handler(callbackEvent({
    code: null,
    cookie: stateCookie({ returnUrl: '//evil.example/path' }),
  }));
  assert.equal(externalOrigin.headers.Location, '/?wt-auth-error=no_code');
});

test('reports configuration and provider failures through safe redirect URLs', async (t) => {
  configureOAuth(t);
  delete process.env.GITHUB_CLIENT_SECRET;
  let fetchCount = 0;
  global.fetch = async () => { fetchCount += 1; };
  const configResponse = await handler(callbackEvent());
  assert.equal(configResponse.headers.Location, '/?wt-auth-error=config_error');
  assert.equal(fetchCount, 0);

  process.env.GITHUB_CLIENT_SECRET = 'test-client-secret';
  global.fetch = async () => ({ json: async () => ({ error: 'bad_verification_code' }) });
  const exchangeResponse = await handler(callbackEvent({ cookie: stateCookie({ returnUrl: '/suggestions' }) }));
  assert.equal(exchangeResponse.headers.Location, '/suggestions?wt-auth-error=token_exchange_failed');
});

test('reports profile lookup failures without issuing an identity cookie', async (t) => {
  configureOAuth(t);
  global.fetch = async (url) => {
    if (url === 'https://github.com/login/oauth/access_token') {
      return { json: async () => ({ access_token: 'contributor-token' }) };
    }
    return { json: async () => ({}) };
  };

  const response = await handler(callbackEvent());
  assert.equal(response.headers.Location, '/track/test?wt-auth-error=user_fetch_failed');
  assert.doesNotMatch(response.headers['Set-Cookie'] || '', /wt-session=/);
});
