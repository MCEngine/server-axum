import { sql, type Kysely } from 'kysely';
import type { Migration } from 'kysely/migration';
import type { DialectTypes } from '../types.js';

/**
 * Worlds open and close instead of being deleted, and carry access rules.
 *
 * `status` is `open` or `closed`. A rule is `require` with a membership type,
 * or `allow` / `deny` with an account; rules for one world are read together
 * and decided in `src/modules/central/access/decision.ts`.
 */
export function migration012WorldAccess(t: DialectTypes): Migration {
  const ts = sql.raw(t.timestamp);
  return {
    async up(db: Kysely<unknown>): Promise<void> {
      await db.schema
        .alterTable('universe_world_property')
        .addColumn('status', 'varchar(16)', (c) => c.notNull().defaultTo('open'))
        .execute();

      await db.schema
        .createTable('universe_world_access')
        .addColumn('id', 'varchar(36)', (c) => c.primaryKey())
        .addColumn('world_id', 'varchar(36)', (c) => c.notNull().references('universe_worlds.id').onDelete('cascade'))
        .addColumn('rule', 'varchar(16)', (c) => c.notNull())
        .addColumn('membership_type', 'varchar(50)')
        .addColumn('account_type', 'varchar(50)')
        .addColumn('account_uuid', 'varchar(36)')
        .addColumn('created_at', ts, (c) => c.notNull())
        .execute();

      await db.schema.createIndex('ix_universe_world_access_world').on('universe_world_access').column('world_id').execute();
    },

    async down(db: Kysely<unknown>): Promise<void> {
      await db.schema.dropTable('universe_world_access').execute();
      await db.schema.alterTable('universe_world_property').dropColumn('status').execute();
    },
  };
}
