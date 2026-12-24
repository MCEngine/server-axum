import { z } from 'zod';
import type { Router } from 'express';
import { errors } from '../../../errors.js';
import { iso, type Clock } from '../../../lib/clock.js';
import { membershipTypeSchema } from '../access/index.js';
import { accountParam } from '../accountParams.js';
import { strictObject } from '../http.js';
import { isActive, type MembershipRepository } from './membership.js';

const membershipBody = strictObject({
  membership_type: membershipTypeSchema,
  expires_at: z.string().datetime({ offset: true }).nullable().default(null),
});

/**
 * `GET|PUT|DELETE /accounts/:accountType/:accountUuid/membership`: the
 * membership type access rules check, with `active` saying whether it counts now.
 */
export function mountMembershipRoutes(router: Router, repo: MembershipRepository, clock: Clock): void {
  const path = '/accounts/:accountType/:accountUuid/membership';

  router.get(path, async (req, res) => {
    const membership = await repo.membership(accountParam(req));
    if (membership === undefined) throw errors.notFound('membership_not_found', 'This account holds no membership.');
    res.json({ membership: { ...membership, active: isActive(membership, clock.now()) } });
  });

  router.put(path, async (req, res) => {
    const body = membershipBody.parse(req.body);
    const expires = body.expires_at === null ? null : new Date(body.expires_at).toISOString();
    const membership = await repo.setMembership(accountParam(req), { ...body, expires_at: expires }, iso(clock.now()));
    res.json({ membership: { ...membership, active: isActive(membership, clock.now()) } });
  });

  router.delete(path, async (req, res) => {
    res.json({ cleared: await repo.clearMembership(accountParam(req)) });
  });
}
