import type { Router } from 'express';
import { z } from 'zod';
import { errors } from '../../../../errors.js';
import { iso, type Clock } from '../../../../lib/clock.js';
import { accountTypeSchema } from '../../accountParams.js';
import { strictObject, uuidParam, uuidSchema } from '../../http.js';
import type { LeaseRepository, LeaseResult } from './leases.js';
import { isAlive, pickInstance } from './liveness.js';
import type { InstanceRepository } from './registry.js';
import type { TicketRepository } from './tickets.js';

/** The repositories the instance routes read. */
export interface InstanceServices {
  instances: InstanceRepository;
  leases: LeaseRepository;
  tickets: TicketRepository;
}

const instanceBody = strictObject({
  name: z.string().trim().min(1).max(64),
  host: z.string().regex(/^[A-Za-z0-9.\-:[\]]{1,255}$/, 'Not a host name or address.'),
  port: z.number().int().min(1).max(65535),
  max_worlds: z.number().int().min(1).max(1000),
});
const serverBody = strictObject({ server_id: uuidSchema });
const leaseBody = strictObject({ server_id: uuidSchema, ttl_seconds: z.number().int().min(5).max(600).default(30) });
const transferBody = strictObject({
  account_type: accountTypeSchema,
  account_uuid: uuidSchema,
  world_id: uuidSchema,
  target_server_id: uuidSchema,
});
const consumeBody = strictObject({ ticket: z.string().regex(/^[A-Za-z0-9_-]{43}$/, 'Not a ticket.'), server_id: uuidSchema });

function leaseRefused(result: Exclude<LeaseResult, { granted: true }>): Error {
  switch (result.reason) {
    case 'held':
      return errors.conflict('lease_held', 'Another instance has this world loaded.', { holder: result.holder });
    case 'instance_full':
      return errors.conflict('instance_full', 'This instance already has max_worlds worlds loaded.');
    case 'instance_unknown':
      return errors.notFound('instance_not_found', 'No such running instance; register it first.');
    case 'world_not_found':
      return errors.notFound('world_not_found', 'No such world.');
  }
}

/**
 * MCRealm's routes for running across many instances: register and beat,
 * lease a world so one instance loads it, find or place a world, and issue
 * and redeem the single use tickets a transferred player carries.
 */
export function mountInstanceRoutes(router: Router, services: InstanceServices, clock: Clock): void {
  const { instances, leases, tickets } = services;
  const now = () => iso(clock.now());

  router.get('/instances', async (_req, res) => {
    const all = await instances.instances(now());
    res.json({ instances: all.map((i) => ({ ...i, alive: isAlive(i.heartbeat_at, clock.now()) })) });
  });

  router.put('/instances/:serverId', async (req, res) => {
    res.json({ instance: await instances.register(uuidParam(req, 'serverId'), instanceBody.parse(req.body), now()) });
  });

  router.post('/instances/:serverId/heartbeat', async (req, res) => {
    if (!(await instances.heartbeat(uuidParam(req, 'serverId'), now()))) throw errors.notFound('instance_not_found', 'No such instance.');
    res.json({ heartbeat_at: now() });
  });

  router.delete('/instances/:serverId', async (req, res) => {
    res.json({ deregistered: await instances.deregister(uuidParam(req, 'serverId')) });
  });

  router.post('/worlds/:worldId/lease', async (req, res) => {
    const body = leaseBody.parse(req.body);
    const result = await leases.acquire(uuidParam(req, 'worldId'), body.server_id, body.ttl_seconds * 1000, clock.now());
    if (!result.granted) throw leaseRefused(result);
    res.json({ lease: { server_id: body.server_id, expires_at: result.expires_at } });
  });

  router.delete('/worlds/:worldId/lease', async (req, res) => {
    const { server_id } = serverBody.parse(req.body);
    res.json({ released: await leases.release(uuidParam(req, 'worldId'), server_id) });
  });

  router.get('/worlds/:worldId/placement', async (req, res) => {
    const worldId = uuidParam(req, 'worldId');
    const location = await leases.locate(worldId, clock.now());
    if (location !== undefined) {
      res.json({ placement: { state: 'loaded', ...location } });
      return;
    }
    const suggested = pickInstance(await instances.instances(now()), clock.now());
    res.json({ placement: { state: 'unloaded', suggested: suggested ?? null } });
  });

  router.post('/transfers', async (req, res) => {
    const result = await tickets.issue(transferBody.parse(req.body), clock.now());
    if (!result.ok) {
      throw result.reason === 'world_not_found'
        ? errors.notFound('world_not_found', 'No such world.')
        : errors.notFound('instance_not_found', 'No such instance.');
    }
    res.status(201).json({ transfer: { ticket: result.ticket, expires_at: result.expires_at } });
  });

  router.post('/transfers/consume', async (req, res) => {
    const body = consumeBody.parse(req.body);
    const transfer = await tickets.consume(body.ticket, body.server_id, clock.now());
    if (transfer === undefined) throw errors.notFound('ticket_invalid', 'This ticket is unknown, used, expired, or for another instance.');
    res.json({ transfer });
  });
}
