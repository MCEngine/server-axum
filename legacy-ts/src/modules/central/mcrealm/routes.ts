import { randomUUID } from 'node:crypto';
import { Router, type Request } from 'express';
import { z } from 'zod';
import { errors } from '../../../errors.js';
import { pathParam } from '../../../http/params.js';
import { iso, type Clock } from '../../../lib/clock.js';
import { strictObject, uuidParam, uuidSchema } from '../http.js';
import {
  accountTypeSchema,
  createUniverseRouter,
  mountPageRoutes,
} from '../universe/index.js';
import { mountAccessRoutes } from '../access/index.js';
import { mountInstanceRoutes } from './instances/index.js';
import { mountBundleRoutes } from './bundles/index.js';
import type { RealmRefusal, RealmStatus } from './repository.js';
import type { CentralRealmServices } from './services.js';

const systemCode = z.string().regex(/^[a-z][a-z0-9_]{0,49}$/, 'Not a system code.');
const realmName = z.string().regex(/^[a-z0-9][a-z0-9_\-]{0,63}$/, 'Not a realm name.');
const displayName = z.string().trim().min(1).max(64);

const realmTypeBody = strictObject({ display_name: displayName });

const newRealmSchema = strictObject({
    id: uuidSchema.optional(),
    realm_type: systemCode,
    realm_name: realmName,
    display_name: displayName,
    account_type: accountTypeSchema.nullable().default(null),
    account_uuid: uuidSchema.nullable().default(null),
  })
  .refine((r) => (r.account_type === null) === (r.account_uuid === null), {
    message: 'account_type and account_uuid are given together or not at all.',
    path: ['account_uuid'],
  });

const realmEditSchema = strictObject({ realm_name: realmName.optional(), display_name: displayName.optional() })
  .refine((e) => e.realm_name !== undefined || e.display_name !== undefined, {
    message: 'Give realm_name, display_name, or both.',
  });

/** Turns a refused realm write into the matching HTTP error. */
function refused(reason: RealmRefusal): Error {
  switch (reason) {
    case 'type_not_found':
      return errors.notFound('realm_type_not_found', 'No such realm type.');
    case 'name_taken':
      return errors.conflict('realm_name_taken', 'Another realm has this name.');
    case 'id_taken':
      return errors.conflict('realm_exists', 'A realm with this id already exists.');
    case 'not_found':
      return errors.notFound('realm_not_found', 'No such realm.');
    case 'world_not_found':
      return errors.notFound('world_not_found', 'No such world.');
  }
}

/**
 * MCRealm's routes, under `/api/mcrealm`: the shared accounts, session lock,
 * worlds and chests, realm types, realms, which realm each world belongs to,
 * and every account's inventory pages, ender chest pages and equipment kept
 * per realm under `/realms/:realmId/accounts/...`, so nothing crosses realms.
 */
export function createCentralRealmRouter(services: CentralRealmServices, clock: Clock): Router {
  const { realms, pages } = services;
  const router = createUniverseRouter(services.universe, clock, services.worldAccess);
  const now = () => iso(clock.now());

  router.get('/realm-types', async (_req, res) => {
    res.json({ realm_types: await realms.realmTypes() });
  });

  router.put('/realm-types/:code', async (req, res) => {
    const code = systemCode.safeParse(pathParam(req, 'code'));
    if (!code.success) throw errors.badRequest('invalid_system_code', 'code is not a system code.');
    const { display_name } = realmTypeBody.parse(req.body);
    res.json({ realm_type: await realms.putRealmType(code.data, display_name, now()) });
  });

  router.get('/realms', async (_req, res) => {
    res.json({ realms: await realms.realms() });
  });

  router.post('/realms', async (req, res) => {
    const body = newRealmSchema.parse(req.body);
    const result = await realms.createRealm({ ...body, id: body.id ?? randomUUID() }, now());
    if (!result.ok) throw refused(result.reason);
    res.status(201).json({ realm: result.value });
  });

  router.get('/realms/:realmId', async (req, res) => {
    const realm = await realms.realm(uuidParam(req, 'realmId'));
    if (realm === undefined) throw refused('not_found');
    res.json({ realm });
  });

  router.patch('/realms/:realmId', async (req, res) => {
    const result = await realms.editRealm(uuidParam(req, 'realmId'), realmEditSchema.parse(req.body), now());
    if (!result.ok) throw refused(result.reason);
    res.json({ realm: result.value });
  });

  for (const [action, status] of [['open', 'open'], ['close', 'closed']] as const satisfies readonly [string, RealmStatus][]) {
    router.post(`/realms/:realmId/${action}`, async (req, res) => {
      const realm = await realms.setRealmStatus(uuidParam(req, 'realmId'), status, now());
      if (realm === undefined) throw refused('not_found');
      res.json({ realm });
    });
  }

  mountAccessRoutes(router, '/realms/:realmId', {
    store: services.realmRules,
    membership: services.worldAccess.memberships,
    clock,
    subjectOf: async (req) => {
      const realm = await realms.realm(uuidParam(req, 'realmId'));
      if (realm === undefined) throw refused('not_found');
      return { id: realm.id, open: realm.status === 'open' };
    },
  });

  router.put('/realms/:realmId/worlds/:worldId', async (req, res) => {
    const result = await realms.assignWorld(uuidParam(req, 'realmId'), uuidParam(req, 'worldId'), now());
    if (!result.ok) throw refused(result.reason);
    res.status(204).end();
  });

  router.delete('/realms/:realmId/worlds/:worldId', async (req, res) => {
    if (!(await realms.unassignWorld(uuidParam(req, 'realmId'), uuidParam(req, 'worldId')))) {
      throw errors.notFound('world_not_in_realm', 'This world is not in this realm.');
    }
    res.status(204).end();
  });

  router.get('/worlds/:worldId/realm', async (req, res) => {
    const realm = await realms.realmOfWorld(uuidParam(req, 'worldId'));
    if (realm === undefined) throw errors.notFound('world_not_in_realm', 'This world is in no realm.');
    res.json({ realm });
  });

  mountInstanceRoutes(router, services.instances, clock);
  mountBundleRoutes(router, services.bundles, clock);

  const realmScope = async (req: Request) => {
    const realmId = uuidParam(req, 'realmId');
    if ((await realms.realm(realmId)) === undefined) throw refused('not_found');
    return { realm_id: realmId };
  };
  mountPageRoutes(router, '/realms/:realmId', pages, realmScope, clock);

  return router;
}
