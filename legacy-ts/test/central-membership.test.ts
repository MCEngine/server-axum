import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { buildCentral, type CentralStack } from './central-helpers.js';

const PLAYER = '11111111-2222-3333-4444-555555555555';
const WORLD = 'cccccccc-3333-0000-0000-000000000003';

for (const base of ['/api/mcmultiverse', '/api/mcrealm']) {
  describe(`account membership on ${base}`, () => {
    let s: CentralStack;
    const membership = `${base}/accounts/player/${PLAYER}/membership`;
    const access = `${base}/worlds/${WORLD}/access/player/${PLAYER}`;

    beforeEach(async () => {
      s = await buildCentral();
      await s.put(`${base}/worlds/${WORLD}`, { world_name: 'vip_lounge' }).expect(200);
      await s.put(`${base}/worlds/${WORLD}/access/rules`, { rules: [{ rule: 'require', membership_type: 'premium' }] }).expect(200);
    });

    afterEach(async () => {
      await s.destroy();
    });

    it('sets, reads and clears a membership, creating the account', async () => {
      await s.get(membership).expect(404);
      const set = await s.put(membership, { membership_type: 'premium' }).expect(200);
      expect(set.body.membership).toMatchObject({ membership_type: 'premium', expires_at: null, active: true });
      await s.get(`${base}/accounts/player/${PLAYER}`).expect(200);
      expect((await s.get(membership).expect(200)).body.membership.membership_type).toBe('premium');
      expect((await s.del(membership).expect(200)).body).toEqual({ cleared: true });
      expect((await s.del(membership).expect(200)).body).toEqual({ cleared: false });
    });

    it('lets a member into a world that requires the type until it expires', async () => {
      expect((await s.get(access).expect(200)).body.access.reason).toBe('membership_required');
      await s.put(membership, { membership_type: 'premium', expires_at: '2026-01-02T00:00:00+07:00' }).expect(200);
      expect((await s.get(access).expect(200)).body.access).toEqual({ allowed: true, via: 'membership' });
      s.at.value = new Date('2026-01-02T00:00:00.000Z');
      expect((await s.get(membership).expect(200)).body.membership).toMatchObject({ expires_at: '2026-01-01T17:00:00.000Z', active: false });
      expect((await s.get(access).expect(200)).body.access.reason).toBe('membership_required');
    });

    it('refuses a malformed membership', async () => {
      await s.put(membership, { membership_type: 'Premium!' }).expect(400);
      await s.put(membership, { membership_type: 'premium', expires_at: 'tomorrow' }).expect(400);
      await s.put(membership, { membership_type: 'premium', plan: 'gold' }).expect(400);
    });
  });
}
