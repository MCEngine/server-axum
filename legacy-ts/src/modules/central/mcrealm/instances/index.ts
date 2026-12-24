import type { Kysely } from 'kysely';
import type { Database } from '../../../../db/schema.js';
import { createLeaseRepository } from './leases.js';
import { createInstanceRepository } from './registry.js';
import type { InstanceServices } from './routes.js';
import { createTicketRepository } from './tickets.js';

export { mountInstanceRoutes, type InstanceServices } from './routes.js';

export function createInstanceServices(db: Kysely<Database>): InstanceServices {
  return {
    instances: createInstanceRepository(db),
    leases: createLeaseRepository(db),
    tickets: createTicketRepository(db),
  };
}
