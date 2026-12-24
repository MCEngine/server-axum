import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { buildCentral, type CentralStack } from './central-helpers.js';
import { pickInstance } from '../src/modules/central/mcrealm/instances/liveness.js';

const base = '/api/mcrealm';
const A = 'aaaaaaaa-0000-0000-0000-00000000000a';
const B = 'bbbbbbbb-0000-0000-0000-00000000000b';
const WORLD = 'cccccccc-3333-0000-0000-000000000003';
const WORLD_2 = 'cccccccc-3333-0000-0000-000000000004';
const PLAYER = '11111111-2222-3333-4444-555555555555';

describe('pickInstance', () => {
  const now = new Date('2026-01-01T00:00:00.000Z');
  const beat = now.toISOString();
  it('picks the alive instance with room and the fewest worlds', () => {
    const picked = pickInstance(
      [
        { server_id: 'c', heartbeat_at: beat, max_worlds: 5, loaded_worlds: 2 },
        { server_id: 'b', heartbeat_at: beat, max_worlds: 1, loaded_worlds: 1 },
        { server_id: 'a', heartbeat_at: '2025-12-31T23:00:00.000Z', max_worlds: 5, loaded_worlds: 0 },
        { server_id: 'd', heartbeat_at: beat, max_worlds: 5, loaded_worlds: 2 },
      ],
      now,
    );
    expect(picked?.server_id).toBe('c');
    expect(pickInstance([], now)).toBeUndefined();
  });
});

describe('MCRealm instances', () => {
  let s: CentralStack;
  const register = (id: string, name: string, maxWorlds = 2) =>
    s.put(`${base}/instances/${id}`, { name, host: `${name}.example.net`, port: 25565, max_worlds: maxWorlds }).expect(200);
  const lease = (world: string, server: string) => s.post(`${base}/worlds/${world}/lease`, { server_id: server });

  beforeEach(async () => {
    s = await buildCentral();
    await s.put(`${base}/worlds/${WORLD}`, { world_name: 'arena' }).expect(200);
    await s.put(`${base}/worlds/${WORLD_2}`, { world_name: 'farm' }).expect(200);
  });

  afterEach(async () => {
    await s.destroy();
  });

  it('registers, beats, lists and deregisters instances', async () => {
    const res = await register(A, 'lobby-1');
    expect(res.body.instance).toMatchObject({ server_id: A, host: 'lobby-1.example.net', port: 25565, loaded_worlds: 0 });
    await s.post(`${base}/instances/${A}/heartbeat`).expect(200);
    await s.post(`${base}/instances/${B}/heartbeat`).expect(404);
    s.at.value = new Date('2026-01-01T00:01:00.000Z');
    expect((await s.get(`${base}/instances`).expect(200)).body.instances[0].alive).toBe(false);
    expect((await s.del(`${base}/instances/${A}`).expect(200)).body).toEqual({ deregistered: true });
    await s.put(`${base}/instances/${A}`, { name: 'x', host: 'bad host!', port: 1, max_worlds: 1 }).expect(400);
  });

  it('lets one instance at a time load a world, and hands it over when the holder stops beating', async () => {
    await register(A, 'lobby-1');
    await register(B, 'lobby-2');
    await lease(WORLD, A).expect(200);
    await lease(WORLD, A).expect(200);
    const held = await lease(WORLD, B).expect(409);
    expect(held.body.error.details.holder).toMatchObject({ server_id: A, host: 'lobby-1.example.net', port: 25565 });

    const placement = await s.get(`${base}/worlds/${WORLD}/placement`).expect(200);
    expect(placement.body.placement).toMatchObject({ state: 'loaded', server_id: A });

    s.at.value = new Date('2026-01-01T00:00:20.000Z');
    await s.post(`${base}/instances/${B}/heartbeat`).expect(200);
    s.at.value = new Date('2026-01-01T00:00:40.000Z');
    await lease(WORLD, B).expect(200);
    expect((await s.get(`${base}/worlds/${WORLD}/placement`).expect(200)).body.placement.server_id).toBe(B);
  });

  it('refuses a lease past max_worlds, for an unknown instance or world, and releases only the holder', async () => {
    await register(A, 'lobby-1', 1);
    await lease(WORLD, A).expect(200);
    expect((await lease(WORLD_2, A).expect(409)).body.error.code).toBe('instance_full');
    await lease(WORLD, B).expect(404);
    await lease('dddddddd-0000-0000-0000-000000000000', A).expect(404);
    expect((await s.del(`${base}/worlds/${WORLD}/lease`).send({ server_id: B }).expect(200)).body.released).toBe(false);
    expect((await s.del(`${base}/worlds/${WORLD}/lease`).send({ server_id: A }).expect(200)).body.released).toBe(true);
    await lease(WORLD_2, A).expect(200);
  });

  it('suggests the least loaded instance for a world nobody has loaded', async () => {
    await register(A, 'lobby-1');
    await register(B, 'lobby-2');
    await lease(WORLD_2, A).expect(200);
    const placement = await s.get(`${base}/worlds/${WORLD}/placement`).expect(200);
    expect(placement.body.placement).toMatchObject({ state: 'unloaded', suggested: { server_id: B } });
  });

  it('issues a single use transfer ticket that only its target instance redeems in time', async () => {
    await register(A, 'lobby-1');
    await register(B, 'lobby-2');
    const body = { account_type: 'player', account_uuid: PLAYER, world_id: WORLD, target_server_id: B };
    const { ticket } = (await s.post(`${base}/transfers`, body).expect(201)).body.transfer;

    await s.post(`${base}/transfers/consume`, { ticket, server_id: A }).expect(404);
    const redeemed = await s.post(`${base}/transfers/consume`, { ticket, server_id: B }).expect(200);
    expect(redeemed.body.transfer).toEqual({ account_type: 'player', account_uuid: PLAYER, world_id: WORLD });
    await s.post(`${base}/transfers/consume`, { ticket, server_id: B }).expect(404);

    const late = (await s.post(`${base}/transfers`, body).expect(201)).body.transfer.ticket;
    s.at.value = new Date('2026-01-01T00:00:31.000Z');
    await s.post(`${base}/transfers/consume`, { ticket: late, server_id: B }).expect(404);
    await s.post(`${base}/transfers`, { ...body, target_server_id: 'dddddddd-0000-0000-0000-000000000000' }).expect(404);
  });
});
