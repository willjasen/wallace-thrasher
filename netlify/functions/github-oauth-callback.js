// Netlify Function: github-oauth-callback
'use strict';

const crypto = require('crypto');
const {
  STATE_COOKIE,
  SESSION_COOKIE,
  deriveKeys,
  signPayload,
  verifySignedPayload,
  getCookie,
  cookieHeader,
  clearCookie,
  parseOrigin,
  safeReturnPath,
  addError,
} = require('./oauth-session');

const TOKEN_TTL_MS = 4 * 60 * 60 * 1000;

function encryptToken(plaintext, encKey) {
  const iv = crypto.randomBytes(12);
  const cipher = crypto.createCipheriv('aes-256-gcm', encKey, iv);
  const enc = Buffer.concat([cipher.update(plaintext, 'utf8'), cipher.final()]);
  return `${iv.toString('hex')}:${enc.toString('hex')}:${cipher.getAuthTag().toString('hex')}`;
}

function redirect(location, extraHeaders = {}) {
  return {
    statusCode: 302,
    headers: { Location: location, ...extraHeaders },
    body: '',
  };
}

exports.handler = async (event) => {
  const q = event.queryStringParameters || {};
  const code = q.code;
  const state = q.state;
  const clientId = process.env.GITHUB_CLIENT_ID;
  const clientSecret = process.env.GITHUB_CLIENT_SECRET;
  const oauthSecret = process.env.GITHUB_OAUTH_SECRET;
  const origin = parseOrigin(event);

  if (!clientId || !clientSecret || !oauthSecret || !origin) {
    return redirect('/?wt-auth-error=config_error');
  }

  const stateCookie = getCookie(event, STATE_COOKIE);
  const stateData = verifySignedPayload(oauthSecret, stateCookie);
  if (
    !stateData ||
    typeof state !== 'string' ||
    state.length !== stateData.nonce.length ||
    !crypto.timingSafeEqual(Buffer.from(state), Buffer.from(stateData.nonce)) ||
    stateData.exp < Date.now()
  ) {
    return redirect('/?wt-auth-error=invalid_state', {
      'Set-Cookie': clearCookie(STATE_COOKIE),
    });
  }

  const returnUrl = safeReturnPath(origin, stateData.returnUrl);
  const clearState = { 'Set-Cookie': clearCookie(STATE_COOKIE) };
  if (!code) {
    return redirect(addError(returnUrl, 'no_code'), clearState);
  }

  let accessToken;
  try {
    const tokenRes = await fetch('https://github.com/login/oauth/access_token', {
      method: 'POST',
      headers: {
        Accept: 'application/json',
        'Content-Type': 'application/json',
        'User-Agent': 'wallace-thrasher-oauth/1.0',
      },
      body: JSON.stringify({
        client_id: clientId,
        client_secret: clientSecret,
        code,
        code_verifier: stateData.verifier,
        redirect_uri: `${origin}/.netlify/functions/github-oauth-callback`,
      }),
    });
    const tokenData = await tokenRes.json();
    if (tokenData.error || !tokenData.access_token) {
      console.error('github-oauth-callback: token exchange failed:', tokenData.error_description || tokenData.error);
      return redirect(addError(returnUrl, 'token_exchange_failed'), clearState);
    }
    accessToken = tokenData.access_token;
  } catch (err) {
    console.error('github-oauth-callback: token exchange error:', err);
    return redirect(addError(returnUrl, 'token_exchange_failed'), clearState);
  }

  let user;
  try {
    const userRes = await fetch('https://api.github.com/user', {
      headers: {
        Authorization: `Bearer ${accessToken}`,
        Accept: 'application/vnd.github+json',
        'X-GitHub-Api-Version': '2022-11-28',
        'User-Agent': 'wallace-thrasher-oauth/1.0',
      },
    });
    user = await userRes.json();
    if (!user.login) throw new Error('No login in user response');
  } catch (err) {
    console.error('github-oauth-callback: user fetch error:', err);
    return redirect(addError(returnUrl, 'user_fetch_failed'), clearState);
  }

  const { sigKey, encKey } = deriveKeys(oauthSecret);
  const exp = Date.now() + TOKEN_TTL_MS;
  const jti = crypto.randomBytes(16).toString('hex');
  const token_enc = encryptToken(accessToken, encKey);
  const sig = crypto.createHmac('sha256', sigKey)
    .update(`${user.login}|${exp}|${jti}|${token_enc}`)
    .digest('hex');

  const identity = signPayload(oauthSecret, {
    login: user.login,
    name: user.name || user.login,
    avatar_url: user.avatar_url,
    exp,
    jti,
    sig,
    token_enc,
  });

  return {
    statusCode: 302,
    headers: {
      Location: returnUrl,
      'Set-Cookie': cookieHeader(SESSION_COOKIE, identity, {
        maxAge: Math.floor(TOKEN_TTL_MS / 1000),
        expires: new Date(exp),
      }),
    },
    multiValueHeaders: {
      'set-cookie': [
        clearCookie(STATE_COOKIE),
      ],
    },
    body: '',
  };
};

exports.deriveKeys = deriveKeys;
