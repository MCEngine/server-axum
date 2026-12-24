import type { Kysely } from 'kysely';
import type { Database } from '../../../db/schema.js';
import { createAccessRuleStore } from '../access/index.js';
import { createMembershipRepository } from './membership.js';
import type { WorldAccess } from './routes.js';

/** The world access rules and account memberships both plugins share. */
export function createWorldAccess(db: Kysely<Database>): WorldAccess {
  return {
    rules: createAccessRuleStore(db, { table: 'universe_world_access', subjectColumn: 'world_id' }),
    memberships: createMembershipRepository(db),
  };
}
