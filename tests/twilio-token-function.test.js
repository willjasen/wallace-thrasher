'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const { handler } = require('../twilio/token-function');

class MockResponse {
  constructor() {
    this.statusCode = 200;
    this.headers = {};
    this.body = null;
  }

  appendHeader(name, value) {
    this.headers[name] = value;
  }

  setStatusCode(statusCode) {
    this.statusCode = statusCode;
  }

  setBody(body) {
    this.body = body;
  }
}

function invoke(context, event) {
  return new Promise((resolve, reject) => {
    handler(context, event, (error, response) => {
      if (error) reject(error);
      else resolve(response);
    });
  });
}

function baseContext(syncItemFetch) {
  let syncItemUpdate = null;
  const item = {
    fetch: async () => {
      if (typeof syncItemFetch === 'function') return syncItemFetch();
      return syncItemFetch;
    },
    update: async (value) => {
      syncItemUpdate = value;
      return value;
    },
  };

  return {
    context: {
      ACCOUNT_SID: 'account-sid',
      TWILIO_API_KEY: 'api-key',
      TWILIO_API_SECRET: 'api-secret',
      TWIML_APP_SID: 'twiml-app-sid',
      WEB_CALL_IDENTITY_SECRET: 'identity-secret',
      WEB_CALL_PROXY_SECRET: 'proxy-secret',
      getTwilioClient: () => ({
        sync: {
          v1: {
            services: () => ({
              syncMaps: () => ({
                syncMapItems: () => item,
              }),
            }),
          },
        },
      }),
    },
    getSyncItemUpdate: () => syncItemUpdate,
  };
}

function installTokenMocks() {
  const originalTwilio = global.Twilio;
  const issued = [];

  class AccessToken {
    constructor(accountSid, apiKey, apiSecret, options) {
      this.accountSid = accountSid;
      this.apiKey = apiKey;
      this.apiSecret = apiSecret;
      this.options = options;
      this.grants = [];
      issued.push(this);
    }

    addGrant(grant) {
      this.grants.push(grant);
    }

    toJwt() {
      return JSON.stringify({
        accountSid: this.accountSid,
        apiKey: this.apiKey,
        identity: this.options.identity,
        ttl: this.options.ttl,
        outgoingApplicationSid: this.grants[0].outgoingApplicationSid,
      });
    }
  }
  AccessToken.VoiceGrant = class VoiceGrant {
    constructor(options) {
      Object.assign(this, options);
    }
  };

  global.Twilio = {
    Response: MockResponse,
    jwt: {
      AccessToken,
      VoiceGrant: class VoiceGrant {
        constructor(options) {
          Object.assign(this, options);
        }
      },
    },
  };

  return {
    issued,
    restore: () => {
      if (originalTwilio === undefined) delete global.Twilio;
      else global.Twilio = originalTwilio;
    },
  };
}

test('token endpoint handles CORS origins and OPTIONS preflight', async (t) => {
  const mocks = installTokenMocks();
  t.after(mocks.restore);
  const { context } = baseContext({ data: {} });

  for (const origin of [
    'https://stretchie.net',
    'https://www.stretchie.org',
    'http://localhost:3000',
    'http://127.0.0.1',
  ]) {
    const response = await invoke(context, {
      request: { method: 'OPTIONS', headers: { origin } },
    });
    assert.equal(response.statusCode, 204);
    assert.equal(response.headers['Access-Control-Allow-Origin'], origin);
    assert.equal(response.headers['Access-Control-Allow-Methods'], 'GET, OPTIONS');
  }

  const fallback = await invoke(context, {
    request: { method: 'OPTIONS', headers: { origin: 'https://evil.example' } },
  });
  assert.equal(fallback.headers['Access-Control-Allow-Origin'], 'https://stretchie.net');
});

test('token endpoint reports missing configuration and proxy authorization failures', async (t) => {
  const mocks = installTokenMocks();
  t.after(mocks.restore);
  const { context } = baseContext({ data: {} });

  const missing = await invoke({ getTwilioClient: context.getTwilioClient }, {
    request: { method: 'GET', headers: {} },
  });
  assert.equal(missing.statusCode, 500);
  assert.equal(missing.headers['Content-Type'], 'application/json');
  assert.deepEqual(missing.body, { error: 'Browser calling is not configured.' });

  const forbidden = await invoke(context, {
    request: { method: 'GET', headers: { authorization: 'Bearer wrong' } },
  });
  assert.equal(forbidden.statusCode, 403);
  assert.deepEqual(forbidden.body, { error: 'Forbidden.' });
});

test('token endpoint validates browser identity before issuing', async (t) => {
  const mocks = installTokenMocks();
  t.after(mocks.restore);
  const { context } = baseContext({ data: {} });
  const headers = { authorization: 'Bearer proxy-secret' };

  const missingIdentity = await invoke(context, {
    request: { method: 'GET', headers },
  });
  assert.equal(missingIdentity.statusCode, 400);
  assert.deepEqual(missingIdentity.body, { error: 'Invalid browser identity.' });

  const badIdentity = await invoke(context, {
    request: {
      method: 'GET',
      headers: { ...headers, 'x-web-caller-identity': 'invalid identity' },
    },
  });
  assert.equal(badIdentity.statusCode, 400);
});

test('token endpoint returns cooldown status for blocked and recently called identities', async (t) => {
  const mocks = installTokenMocks();
  t.after(mocks.restore);
  const now = Date.now();
  const headers = {
    authorization: 'Bearer proxy-secret',
    'x-web-caller-identity': 'stretchie-web-test_123',
  };

  const blocked = baseContext({ data: { blockedUntil: now + 60000 } });
  const blockedResponse = await invoke(blocked.context, {
    request: { method: 'GET', headers },
  });
  assert.equal(blockedResponse.statusCode, 429);
  assert.equal(blockedResponse.headers['Content-Type'], 'application/json');
  assert.equal(blockedResponse.body.error, 'call_timeout');
  assert.equal(blockedResponse.body.retryAt, now + 60000);

  const recent = baseContext({ data: { lastCallAt: now - 2000 } });
  const recentResponse = await invoke(recent.context, {
    request: { method: 'GET', headers },
  });
  assert.equal(recentResponse.statusCode, 429);
  assert.equal(recentResponse.body.retryAt, now - 2000 + 10000);
});

test('token endpoint issues a Voice SDK token with the hashed identity', async (t) => {
  const mocks = installTokenMocks();
  t.after(mocks.restore);
  const { context } = baseContext({ data: {} });
  const browserIdentity = 'stretchie-web-test_123';
  const response = await invoke(context, {
    request: {
      method: 'GET',
      headers: {
        authorization: 'Bearer proxy-secret',
        'x-web-caller-identity': browserIdentity,
        origin: 'https://stretchie.net',
      },
    },
  });

  assert.equal(response.statusCode, 200);
  assert.equal(response.headers['Content-Type'], 'application/json');
  assert.equal(response.headers['Cache-Control'], 'no-store');
  assert.equal(response.headers['Access-Control-Allow-Origin'], 'https://stretchie.net');

  const claims = JSON.parse(response.body.token);
  const digest = crypto
    .createHmac('sha256', 'identity-secret')
    .update(browserIdentity)
    .digest('hex');
  assert.equal(claims.accountSid, 'account-sid');
  assert.equal(claims.apiKey, 'api-key');
  assert.equal(claims.identity, `web_${digest}`);
  assert.equal(claims.ttl, 600);
  assert.equal(claims.outgoingApplicationSid, 'twiml-app-sid');
});
