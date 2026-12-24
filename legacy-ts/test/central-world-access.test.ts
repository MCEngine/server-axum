import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { buildCentral, type CentralStack } from './central-helpers.js';
import { decideAccess, type AccessRule } from '../src/modules/central/access/decision.js';

const PLAYER = { account_type: 'player', account_uuid: '11111111-2222-3333-4444-555555555555' };
const OTHER = { account_type: 'player', account_uuid: '99999999-2222-3333-4444-555555555555' };
const WORLD = 'cccccccc-3333-0000-0000-000000000003';

describe('decideAccess', () => {
  const premium: AccessRule = { rule: 'require', membership_type: 'premium' };

  it('refuses everyone while closed', () => {
    expect(decideAccess({ open: false, rules: [], account: PLAYER, membership: null })).toMatchObject({ allowed: false, reason: 'closed' });
  });

  it('is open to all with no require rule', () => {
    expect(decideAccess({ open: true, rules: [], account: PLAYER, membership: null })).toEqual({ allowed: true, via: 'open' });
  });

  it('asks for one of the required membership types', () => {
    const rules = [premium, { rule: 'require', membership_type: 'vip' } as AccessRule];
    expect(decideAccess({ open: true, rules, account: PLAYER, membership: null })).toEqual({
      allowed: false,
      reason: 'membership_required',
      required_membership: ['premium', 'vip'],
    });
    expect(decideAccess({ open: true, rules, account: PLAYER, membership: 'vip' })).toEqual({ allowed: true, via: 'membership' });
  });

  it('lets an allowed account past the requirement and a denied one never', () => {
    const rules: AccessRule[] = [premium, { rule: 'allow', ...PLAYER }, { rule: 'deny', ...OTHER }];
    expect(decideAccess({ open: true, rules, account: PLAYER, membership: null })).toEqual({ allowed: true, via: 'allowed' });
    expect(decideAccess({ open: true, rules, account: OTHER, membership: 'premium' })).toMatchObject({ allowed: false, reason: 'denied' });
  });
});

for (const base of ['/api/mcmultiverse', '/api/mcrealm']) {
  describe(`world access routes on ${base}`, () => {
    let s: CentralStack;
    const access = (account = PLAYER) => `${base}/worlds/${WORLD}/access/${account.account_type}/${account.account_uuid}`;

    beforeEach(async () => {
      s = await buildCentral();
      await s.put(`${base}/worlds/${WORLD}`, { world_name: 'arena' }).expect(200);
    });

    afterEach(async () => {
      await s.destroy();
    });

    it('opens and closes a world and never deletes it', async () => {
      expect((await s.get(`${base}/worlds/${WORLD}`).expect(200)).body.world.status).toBe('open');
      await s.post(`${base}/worlds/${WORLD}/close`).expect(200);
      expect((await s.get(access()).expect(200)).body.access).toMatchObject({ allowed: false, reason: 'closed' });
      await s.post(`${base}/worlds/${WORLD}/open`).expect(200);
      expect((await s.get(access()).expect(200)).body.access).toEqual({ allowed: true, via: 'open' });
      await s.del(`${base}/worlds/${WORLD}`).expect(404);
      await s.post(`${base}/worlds/dddddddd-0000-0000-0000-000000000000/close`).expect(404);
    });

    it('adds, lists, removes and replaces rules', async () => {
      const rule = { rule: 'deny', ...PLAYER };
      expect((await s.post(`${base}/worlds/${WORLD}/access/rules`, rule).expect(201)).body.added).toBe(true);
      expect((await s.post(`${base}/worlds/${WORLD}/access/rules`, rule).expect(200)).body.added).toBe(false);
      expect((await s.get(access()).expect(200)).body.access).toMatchObject({ allowed: false, reason: 'denied' });
      expect((await s.get(access(OTHER)).expect(200)).body.access.allowed).toBe(true);

      const removed = await s.del(`${base}/worlds/${WORLD}/access/rules`).send(rule).expect(200);
      expect(removed.body).toEqual({ removed: true, rules: [] });

      const replaced = await s
        .put(`${base}/worlds/${WORLD}/access/rules`, { rules: [{ rule: 'require', membership_type: 'premium' }, { rule: 'allow', ...OTHER }] })
        .expect(200);
      expect(replaced.body.rules).toHaveLength(2);
      expect((await s.get(access()).expect(200)).body.access).toMatchObject({ reason: 'membership_required', required_membership: ['premium'] });
      expect((await s.get(access(OTHER)).expect(200)).body.access).toEqual({ allowed: true, via: 'allowed' });
      await s.put(`${base}/worlds/${WORLD}/access/rules`, { rules: [] }).expect(200);
      expect((await s.get(`${base}/worlds/${WORLD}/access/rules`).expect(200)).body.rules).toEqual([]);
    });

    it('refuses a malformed rule', async () => {
      await s.post(`${base}/worlds/${WORLD}/access/rules`, { rule: 'require' }).expect(400);
      await s.post(`${base}/worlds/${WORLD}/access/rules`, { rule: 'allow', membership_type: 'premium' }).expect(400);
      await s.post(`${base}/worlds/${WORLD}/access/rules`, { rule: 'require', membership_type: 'premium', extra: 1 }).expect(400);
    });
  });
}
