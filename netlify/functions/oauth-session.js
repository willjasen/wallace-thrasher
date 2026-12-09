'use strict';

const crypto = require('crypto');

const STATE_COOKIE = 'wt-oauth-state';
const SESSION_COOKIE = 'wt-session';
const STATE_TTL_MS = 10 * 60 * 1000;

function deriveKeys(secret) {
  const ikm = Buffer.from(secret, 'utf8');
  const salt = Buffer.from('wt-oauth-v1', 'utf8');
  return {
    sigKey: Buffer.from(crypto.hkdfSync('sha256', ikm, salt, Buffer.from('sign'), 32)),
    encKey: Buffer.from(crypto.hkdfSync('sha256', ikm, salt, Buffer.from('encrypt'), 32)),
  };
}

function hmac(secret, value) {
  return crypto.createHmac('sha256', deriveKeys(secret).sigKey).update(value).digest('base64url');
}

function base64Json(value) {
  return Buffer.from(JSON.stringify(value), 'utf8').toString('base64url');
}

function parseBase64Json(value) {
  return JSON.parse(Buffer.from(value, 'base64url').toString('utf8'));
}

function signPayload(secret, payload) {
  const encoded = base64Json(payload);
  return `${encoded}.${hmac(secret, encoded)}`;
}

function verifySignedPayload(secret, value) {
  if (!value || typeof value !== 'string') return null;
  const parts = value.split('.');
  if (parts.length !== 2) return null;
  const expected = hmac(secret, parts[0]);
  const actual = Buffer.from(parts[1]);
  const wanted = Buffer.from(expected);
  if (actual.length !== wanted.length || !crypto.timingSafeEqual(actual, wanted)) return null;
  try {
    return parseBase64Json(parts[0]);
  } catch (_) {
    return null;
  }
}

function getCookie(event, name) {
  const headers = event && event.headers ? event.headers : {};
  const raw = headers.cookie || headers.Cookie;
  if (!raw) return null;
  for (const part of raw.split(';')) {
    const index = part.indexOf('=');
    if (index === -1) continue;
    const key = part.slice(0, index).trim();
    if (key === name) return decodeURIComponent(part.slice(index + 1).trim());
  }
  return null;
}

function cookieHeader(name, value, options) {
  const parts = [`${name}=${encodeURIComponent(value)}`, 'Path=/', 'HttpOnly', 'Secure', 'SameSite=Lax'];
  if (options.maxAge !== undefined) parts.push(`Max-Age=${options.maxAge}`);
  if (options.expires) parts.push(`Expires=${options.expires.toUTCString()}`);
  return parts.join('; ');
}

function clearCookie(name) {
  return cookieHeader(name, '', { expires: new Date(0), maxAge: 0 });
}

function parseOrigin(event) {
  const headers = event && event.headers ? event.headers : {};
  const configured = process.env.URL || process.env.DEPLOY_PRIME_URL;
  if (configured) {
    try { return new URL(configured).origin; } catch (_) {}
  }
  const host = headers['x-forwarded-host'] || headers.host;
  if (!host) return null;
  const proto = headers['x-forwarded-proto'] || 'https';
  try { return new URL(`${proto}://${host}`).origin; } catch (_) { return null; }
}

function safeReturnPath(origin, value) {
  if (typeof value !== 'string') return '/';
  try {
    const url = new URL(value, origin);
    if (url.origin !== origin) return '/';
    return `${url.pathname}${url.search}${url.hash}`;
  } catch (_) {
    return '/';
  }
}

function addError(location, code) {
  const origin = parseOrigin({ headers: {} }) || 'https://wallace-thrasher.net';
  try {
    const url = new URL(location, origin);
    url.searchParams.set('wt-auth-error', code);
    url.hash = '';
    return `${url.pathname}${url.search}`;
  } catch (_) {
    return `/?wt-auth-error=${encodeURIComponent(code)}`;
  }
}

module.exports = {
  STATE_COOKIE,
  SESSION_COOKIE,
  STATE_TTL_MS,
  deriveKeys,
  signPayload,
  verifySignedPayload,
  getCookie,
  cookieHeader,
  clearCookie,
  parseOrigin,
  safeReturnPath,
  addError,
};
