import { createHash } from 'node:crypto';
import request from 'supertest';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { buildCentral, SECRET, type CentralStack } from './central-helpers.js';
import { signedHeader } from './central-signing.js';

const base = '/api/mcrealm';
const A = 'aaaaaaaa-0000-0000-0000-00000000000a';
const B = 'bbbbbbbb-0000-0000-0000-00000000000b';
const WORLD = 'cccccccc-3333-0000-0000-000000000003';
const zip = Buffer.from('PK\u0003\u0004 a zipped world folder');
const sha = (b: Buffer) => createHash('sha256').update(b).digest('hex');

describe('MCRealm world bundles', () => {
  let s: CentralStack;
  const upload = (server: string, body: Buffer, declared = sha(body)) =>
    request(s.app)
      .put(`${base}/worlds/${WORLD}/bundle/${server}`)
      .set('Authorization', `Bearer ${SECRET}`)
      .set('Content-Type', 'application/zip')
      .set('x-mcc-content-sha256', declared)
      .send(body);

  beforeEach(async () => {
    s = await buildCentral({ MCCENTRAL_SERVER_API_KEY: SECRET }, { worldBundleMaxBytes: 64 });
    await s.put(`${base}/worlds/${WORLD}`, { world_name: 'arena' }).expect(200);
    for (const [id, name] of [[A, 'one'], [B, 'two']]) {
      await s.put(`${base}/instances/${id}`, { name, host: `${name}.example.net`, port: 25565, max_worlds: 2 }).expect(200);
    }
    await s.post(`${base}/worlds/${WORLD}/lease`, { server_id: A }).expect(200);
  });

  afterEach(async () => {
    await s.destroy();
  });

  it('lets the lease holder upload and anyone with the key download', async () => {
    await s.get(`${base}/worlds/${WORLD}/bundle/info`).expect(404);
    const res = await upload(A, zip).expect(200);
    expect(res.body.bundle).toMatchObject({ size_bytes: zip.length, sha256: sha(zip), uploaded_by: A });

    const info = await s.get(`${base}/worlds/${WORLD}/bundle/info`).expect(200);
    expect(info.body.bundle).toMatchObject({ sha256: sha(zip), size_bytes: zip.length });
    const download = await s.get(`${base}/worlds/${WORLD}/bundle`).buffer(true).parse((r, done) => {
      const chunks: Buffer[] = [];
      r.on('data', (c: Buffer) => chunks.push(c));
      r.on('end', () => done(null, Buffer.concat(chunks)));
    }).expect(200);
    expect(download.body).toEqual(zip);
    expect(download.headers['x-mcc-content-sha256']).toBe(sha(zip));
  });

  it('replaces the previous bundle and deletes its bytes', async () => {
    await upload(A, zip).expect(200);
    const first = (await s.central.realm.bundles.bundles.current(WORLD))!.storage_key;
    const next = Buffer.from('PK\u0003\u0004 the world, later');
    await upload(A, next).expect(200);
    await expect(s.central.realm.bundles.storage.size(first)).rejects.toThrow();
    expect((await s.get(`${base}/worlds/${WORLD}/bundle/info`).expect(200)).body.bundle.sha256).toBe(sha(next));
  });

  it('refuses an upload from another instance, a wrong hash, a missing hash, a wrong type and an oversized body', async () => {
    expect((await upload(B, zip).expect(409)).body.error.code).toBe('lease_not_held');
    expect((await upload(A, zip, 'f'.repeat(64)).expect(400)).body.error.code).toBe('checksum_mismatch');
    await request(s.app)
      .put(`${base}/worlds/${WORLD}/bundle/${A}`)
      .set('Authorization', `Bearer ${SECRET}`)
      .set('Content-Type', 'application/zip')
      .send(zip)
      .expect(400);
    await request(s.app)
      .put(`${base}/worlds/${WORLD}/bundle/${A}`)
      .set('Authorization', `Bearer ${SECRET}`)
      .set('Content-Type', 'text/plain')
      .set('x-mcc-content-sha256', sha(zip))
      .send(zip.toString())
      .expect(400);
    expect((await upload(A, Buffer.alloc(65, 1)).expect(413)).body.error.code).toBe('bundle_too_large');
    await s.get(`${base}/worlds/${WORLD}/bundle/info`).expect(404);
  });

  it('accepts a signed upload whose signature covers the declared hash', async () => {
    const { key } = (await s.central.keys.issue('one', ['mcrealm']))!;
    const path = `${base}/worlds/${WORLD}/bundle/${A}`;
    const header = signedHeader(key, 'put', path, zip, s.at.value);
    await request(s.app)
      .put(path)
      .set('Authorization', header)
      .set('Content-Type', 'application/zip')
      .set('x-mcc-content-sha256', sha(zip))
      .send(zip)
      .expect(200);
    const forged = signedHeader(key, 'put', path, zip, s.at.value);
    const other = Buffer.from('PK\u0003\u0004 something else');
    await request(s.app)
      .put(path)
      .set('Authorization', forged)
      .set('Content-Type', 'application/zip')
      .set('x-mcc-content-sha256', sha(other))
      .send(other)
      .expect(401);
  });
});
