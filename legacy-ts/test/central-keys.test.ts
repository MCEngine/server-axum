import request from 'supertest';
import { afterEach, describe, expect, it } from 'vitest';
import { buildCentral, SECRET, type CentralStack } from './central-helpers.js';
import { parseScopes, grants } from '../src/modules/central/keys/scopes.js';
import { createWindowLimiter } from '../src/modules/central/rateLimit.js';
import { parseKey, publicKeyOf } from '../src/modules/central/keys/keyMaterial.js';
import { createReplayGuard } from '../src/modules/central/keys/replayGuard.js';
import { parseSignatureHeader } from '../src/modules/central/keys/signature.js';
import { signedHeader } from './central-signing.js';

const PLAYER = '11111111-2222-3333-4444-555555555555';

describe('central key scopes', () => {
  it('parses a comma separated list and refuses unknown families', () => {
    expect(parseScopes('mcrealm, mcmultiverse,mcrealm')).toEqual(['mcrealm', 'mcmultiverse']);
    expect(parseScopes('*')).toEqual(['*']);
    expect(() => parseScopes('')).toThrow(/at least one/);
    expect(() => parseScopes('mcrealm,nope')).toThrow(/nope/);
  });

  it('grants a family by name or by the wildcard', () => {
    expect(grants(['mcrealm'], 'mcrealm')).toBe(true);
    expect(grants(['mcrealm'], 'economy')).toBe(false);
    expect(grants(['*'], 'economy')).toBe(true);
  });
});

describe('the window limiter', () => {
  it('refuses past the limit and forgets every count when the window rolls', () => {
    const at = { value: new Date('2026-01-01T00:00:10.000Z') };
    const limiter = createWindowLimiter(2, 60_000, { now: () => at.value });
    expect(limiter.take('a')).toEqual({ allowed: true });
    expect(limiter.take('a')).toEqual({ allowed: true });
    expect(limiter.take('a')).toEqual({ allowed: false, retryAfterSeconds: 50 });
    expect(limiter.take('b')).toEqual({ allowed: true });
    at.value = new Date('2026-01-01T00:01:00.000Z');
    expect(limiter.take('a')).toEqual({ allowed: true });
  });
});

describe('the replay guard', () => {
  it('admits a fresh nonce once and refuses stale or future timestamps', () => {
    const at = { value: new Date('2026-01-01T00:00:00.000Z') };
    const guard = createReplayGuard(60_000, { now: () => at.value });
    const now = at.value.getTime();
    expect(guard.admit('k', 'nonce-aaaaaaaaaaaaaa', now)).toBe(true);
    expect(guard.admit('k', 'nonce-aaaaaaaaaaaaaa', now)).toBe(false);
    expect(guard.admit('other', 'nonce-aaaaaaaaaaaaaa', now)).toBe(true);
    expect(guard.admit('k', 'nonce-bbbbbbbbbbbbbb', now - 61_000)).toBe(false);
    expect(guard.admit('k', 'nonce-cccccccccccccc', now + 61_000)).toBe(false);
  });
});

describe('signature headers', () => {
  it('reads a well formed header and refuses anything else', () => {
    expect(parseSignatureHeader('MCC-MLDSA65 key=abc,ts=1700000000000,nonce=AAAAAAAAAAAAAAAAAAAAAA,sig=AQID')).toMatchObject({
      keyId: 'abc',
      timestamp: 1700000000000,
      nonce: 'AAAAAAAAAAAAAAAAAAAAAA',
    });
    expect(parseSignatureHeader('Bearer x')).toBeUndefined();
    expect(parseSignatureHeader('MCC-MLDSA65 key=abc,ts=1,nonce=short,sig=AQID')).toBeUndefined();
    expect(parseSignatureHeader('MCC-MLDSA65 key=abc,ts=1700000000000,sig=AQID')).toBeUndefined();
  });
});

describe('central API keys', () => {
  let s: CentralStack;

  afterEach(async () => {
    await s.destroy();
  });

  const call = (key: string, method: 'get' | 'put', path: string, body = '') => {
    const test = request(s.app)[method](path).set('Authorization', signedHeader(key, method, path, body, s.at.value));
    return body === '' ? test : test.set('Content-Type', 'application/json').send(body);
  };

  it('accepts the master key on every family', async () => {
    s = await buildCentral();
    await s.get('/api/mcrealm/worlds').expect(200);
    await s.get('/api/mcmultiverse/worlds').expect(200);
  });

  it('issues a key whose seed derives the stored public key, and stores no secret', async () => {
    s = await buildCentral();
    const issued = (await s.central.keys.issue('lobby-1', ['*']))!;
    const parts = parseKey(issued.key)!;
    expect(parts.id).toBe(issued.record.id);
    const row = await s.db.db.selectFrom('central_api_keys').selectAll().executeTakeFirstOrThrow();
    expect(row.public_key).toBe(Buffer.from(publicKeyOf(parts.seed)).toString('base64'));
    expect(JSON.stringify(row)).not.toContain(issued.key.split('.')[1]);
    expect(await s.central.keys.issue('lobby-1', ['*'])).toBeUndefined();
  });

  it('opens only the families a signed key is scoped to', async () => {
    s = await buildCentral();
    const { key } = (await s.central.keys.issue('lobby-1', ['mcrealm']))!;
    await call(key, 'get', '/api/mcrealm/worlds').expect(200);
    const denied = await call(key, 'get', '/api/mcmultiverse/worlds').expect(403);
    expect(denied.body.error.code).toBe('scope_denied');
  });

  it('verifies the signature over the body', async () => {
    s = await buildCentral();
    const { key } = (await s.central.keys.issue('lobby-1', ['mcrealm']))!;
    const path = '/api/mcrealm/worlds/cccccccc-3333-0000-0000-000000000003';
    const body = JSON.stringify({ world_name: 'arena' });
    await call(key, 'put', path, body).expect(200);
    const tampered = request(s.app)
      .put(path)
      .set('Authorization', signedHeader(key, 'put', path, body, s.at.value))
      .set('Content-Type', 'application/json')
      .send(JSON.stringify({ world_name: 'stolen' }));
    await tampered.expect(401);
  });

  it('refuses a replayed, stale, revoked, unknown or missing credential', async () => {
    s = await buildCentral();
    const { key } = (await s.central.keys.issue('lobby-1', ['mcrealm']))!;
    const header = signedHeader(key, 'get', '/api/mcrealm/worlds', '', s.at.value);
    await request(s.app).get('/api/mcrealm/worlds').set('Authorization', header).expect(200);
    await request(s.app).get('/api/mcrealm/worlds').set('Authorization', header).expect(401);

    const stale = signedHeader(key, 'get', '/api/mcrealm/worlds', '', new Date(s.at.value.getTime() - 120_000));
    await request(s.app).get('/api/mcrealm/worlds').set('Authorization', stale).expect(401);

    const other = (await s.central.keys.issue('lobby-2', ['mcrealm']))!.key;
    const forged = signedHeader(other, 'get', '/api/mcrealm/worlds', '', s.at.value).replace(parseKey(other)!.id, parseKey(key)!.id);
    await request(s.app).get('/api/mcrealm/worlds').set('Authorization', forged).expect(401);

    expect(await s.central.keys.revoke('lobby-1')).toBe(true);
    expect(await s.central.keys.revoke('lobby-1')).toBe(false);
    await call(key, 'get', '/api/mcrealm/worlds').expect(401);
    await request(s.app).get('/api/mcrealm/worlds').set('Authorization', 'Bearer wrong-key-of-length').expect(401);
    await request(s.app).get('/api/mcrealm/worlds').expect(401);
  });

  it('records when a key was last used', async () => {
    s = await buildCentral();
    const { key } = (await s.central.keys.issue('lobby-1', ['mcrealm']))!;
    await call(key, 'get', '/api/mcrealm/worlds').expect(200);
    const [listed] = await s.central.keys.list();
    expect(listed!.last_used_at).toBe('2026-01-01T00:00:00.000Z');
  });

  it('rate limits each caller per minute', async () => {
    s = await buildCentral({ MCCENTRAL_SERVER_API_KEY: SECRET, MCCENTRAL_RATE_LIMIT_PER_MINUTE: '2' });
    await s.put(`/api/mcrealm/accounts/player/${PLAYER}`).expect(201);
    await s.get('/api/mcrealm/worlds').expect(200);
    const limited = await s.get('/api/mcrealm/worlds').expect(429);
    expect(limited.headers['retry-after']).toBe('60');
  });
});

describe('strict central bodies', () => {
  let s: CentralStack;

  afterEach(async () => {
    await s.destroy();
  });

  it('refuses a field the route does not name', async () => {
    s = await buildCentral();
    const world = 'cccccccc-3333-0000-0000-000000000003';
    await s.put(`/api/mcmultiverse/worlds/${world}`, { world_name: 'lobby', id: 'x' }).expect(400);
    await s.put(`/api/mcmultiverse/worlds/${world}`, { world_name: 'lobby' }).expect(200);
    await s
      .put(`/api/mcrealm/realm-types/global`, { display_name: 'Global', created_at: '2000-01-01' })
      .expect(400);
  });
});
