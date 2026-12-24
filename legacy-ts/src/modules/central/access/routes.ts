import { randomUUID } from 'node:crypto';
import type { Request, Router } from 'express';
import { iso, type Clock } from '../../../lib/clock.js';
import { accountParam } from '../accountParams.js';
import { decideAccess } from './decision.js';
import type { MembershipLookup } from './membership.js';
import type { AccessRuleStore } from './ruleStore.js';
import { accessRuleSchema, accessRulesSchema } from './schema.js';

/** The guarded world or realm a request names, and whether it is open. */
export interface AccessSubject {
  id: string;
  open: boolean;
}

export interface AccessRouteDeps {
  store: AccessRuleStore;
  membership: MembershipLookup;
  clock: Clock;
  /** Reads the subject from the request; throws a 404 when it does not exist. */
  subjectOf(req: Request): Promise<AccessSubject>;
}

/**
 * Mounts the rule and check routes of one kind of subject under `base`
 * (`/worlds/:worldId` or `/realms/:realmId`):
 * `GET|PUT|POST|DELETE {base}/access/rules` and
 * `GET {base}/access/:accountType/:accountUuid`.
 */
export function mountAccessRoutes(router: Router, base: string, deps: AccessRouteDeps): void {
  const now = () => iso(deps.clock.now());

  router.get(`${base}/access/rules`, async (req, res) => {
    const subject = await deps.subjectOf(req);
    res.json({ rules: await deps.store.rules(subject.id) });
  });

  router.put(`${base}/access/rules`, async (req, res) => {
    const subject = await deps.subjectOf(req);
    const { rules } = accessRulesSchema.parse(req.body);
    await deps.store.replace(subject.id, rules, randomUUID, now());
    res.json({ rules: await deps.store.rules(subject.id) });
  });

  router.post(`${base}/access/rules`, async (req, res) => {
    const subject = await deps.subjectOf(req);
    const added = await deps.store.add(subject.id, accessRuleSchema.parse(req.body), randomUUID(), now());
    res.status(added ? 201 : 200).json({ added, rules: await deps.store.rules(subject.id) });
  });

  router.delete(`${base}/access/rules`, async (req, res) => {
    const subject = await deps.subjectOf(req);
    const removed = await deps.store.remove(subject.id, accessRuleSchema.parse(req.body));
    res.json({ removed, rules: await deps.store.rules(subject.id) });
  });

  router.get(`${base}/access/:accountType/:accountUuid`, async (req, res) => {
    const subject = await deps.subjectOf(req);
    const key = accountParam(req);
    const account = { account_type: key.accountType, account_uuid: key.accountUuid };
    const decision = decideAccess({
      open: subject.open,
      rules: await deps.store.rules(subject.id),
      account,
      membership: await deps.membership.activeType(account, deps.clock.now()),
    });
    res.json({ access: decision });
  });
}
