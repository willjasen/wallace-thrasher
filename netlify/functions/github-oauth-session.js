'use strict';

const { SESSION_COOKIE, clearCookie, getCookie, verifySignedPayload } = require('./oauth-session');

exports.handler = async (event) => {
  const method = event.httpMethod || 'GET';
  if (method === 'POST') {
    return {
      statusCode: 200,
      headers: {
        'Content-Type': 'application/json',
        'Cache-Control': 'no-store',
        'Set-Cookie': clearCookie(SESSION_COOKIE),
      },
      body: JSON.stringify({ ok: true }),
    };
  }

  if (method !== 'GET') {
    return { statusCode: 405, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ error: 'Method not allowed' }) };
  }

  const value = getCookie(event, SESSION_COOKIE);
  const identity = value && verifySignedPayload(process.env.GITHUB_OAUTH_SECRET, value);
  if (!identity || !identity.login || identity.exp < Date.now()) {
    return {
      statusCode: 200,
      headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' },
      body: JSON.stringify({ identity: null }),
    };
  }

  return {
    statusCode: 200,
    headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' },
    body: JSON.stringify({
      identity: {
        login: identity.login,
        name: identity.name,
        avatar_url: identity.avatar_url,
        exp: identity.exp,
      },
    }),
  };
};
