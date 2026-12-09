'use strict';

const crypto = require('crypto');
const {
  STATE_COOKIE,
  STATE_TTL_MS,
  signPayload,
  cookieHeader,
  parseOrigin,
  safeReturnPath,
} = require('./oauth-session');

exports.handler = async (event) => {
  const clientId = process.env.GITHUB_CLIENT_ID;
  const oauthSecret = process.env.GITHUB_OAUTH_SECRET;
  const origin = parseOrigin(event);
  if (!clientId || !oauthSecret || !origin) {
    return {
      statusCode: 302,
      headers: { Location: '/?wt-auth-error=config_error' },
      body: '',
    };
  }

  const q = event.queryStringParameters || {};
  const returnUrl = safeReturnPath(origin, q.returnUrl || '/');
  const nonce = crypto.randomBytes(32).toString('base64url');
  const verifier = crypto.randomBytes(32).toString('base64url');
  const challenge = crypto.createHash('sha256').update(verifier).digest('base64url');
  const payload = signPayload(oauthSecret, {
    nonce,
    verifier,
    returnUrl,
    exp: Date.now() + STATE_TTL_MS,
  });

  const callbackUri = `${origin}/.netlify/functions/github-oauth-callback`;
  const authorize = new URL('https://github.com/login/oauth/authorize');
  authorize.searchParams.set('client_id', clientId);
  authorize.searchParams.set('redirect_uri', callbackUri);
  authorize.searchParams.set('scope', 'public_repo');
  authorize.searchParams.set('state', nonce);
  authorize.searchParams.set('code_challenge', challenge);
  authorize.searchParams.set('code_challenge_method', 'S256');

  return {
    statusCode: 302,
    headers: {
      Location: authorize.toString(),
      'Set-Cookie': cookieHeader(STATE_COOKIE, payload, { maxAge: Math.floor(STATE_TTL_MS / 1000) }),
    },
    body: '',
  };
};
