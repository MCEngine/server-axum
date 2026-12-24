import { sql, type Kysely } from 'kysely';
import type { Migration } from 'kysely/migration';
import type { DialectTypes } from '../types.js';

/**
 * MCRealm across many game server instances.
 *
 * `mcrealm_instances` is every instance with the address players are
 * transferred to and its heartbeat. `mcrealm_world_leases` says which instance
 * has a world loaded; at most one does. `mcrealm_transfer_tickets` holds the
 * single use tickets a player carries in a transfer cookie, by SHA-256 only.
 */
export function migration015RealmInstances(t: DialectTypes): Migration {
  const ts = sql.raw(t.timestamp);
  return {
    async up(db: Kysely<unknown>): Promise<void> {
      await db.schema
        .createTable('mcrealm_instances')
        .addColumn('server_id', 'varchar(36)', (c) => c.primaryKey())
        .addColumn('name', 'varchar(64)', (c) => c.notNull())
        .addColumn('host', 'varchar(255)', (c) => c.notNull())
        .addColumn('port', 'integer', (c) => c.notNull())
        .addColumn('max_worlds', 'integer', (c) => c.notNull())
        .addColumn('heartbeat_at', ts, (c) => c.notNull())
        .addColumn('created_at', ts, (c) => c.notNull())
        .addColumn('updated_at', ts, (c) => c.notNull())
        .execute();

      await db.schema
        .createTable('mcrealm_world_leases')
        .addColumn('world_id', 'varchar(36)', (c) => c.primaryKey().references('universe_worlds.id').onDelete('cascade'))
        .addColumn('server_id', 'varchar(36)', (c) => c.notNull().references('mcrealm_instances.server_id').onDelete('cascade'))
        .addColumn('acquired_at', ts, (c) => c.notNull())
        .addColumn('expires_at', ts, (c) => c.notNull())
        .execute();

      await db.schema
        .createTable('mcrealm_transfer_tickets')
        .addColumn('ticket_hash', 'varchar(64)', (c) => c.primaryKey())
        .addColumn('account_type', 'varchar(50)', (c) => c.notNull())
        .addColumn('account_uuid', 'varchar(36)', (c) => c.notNull())
        .addColumn('world_id', 'varchar(36)', (c) => c.notNull().references('universe_worlds.id').onDelete('cascade'))
        .addColumn('target_server_id', 'varchar(36)', (c) =>
          c.notNull().references('mcrealm_instances.server_id').onDelete('cascade'),
        )
        .addColumn('expires_at', ts, (c) => c.notNull())
        .addColumn('created_at', ts, (c) => c.notNull())
        .execute();
    },

    async down(db: Kysely<unknown>): Promise<void> {
      await db.schema.dropTable('mcrealm_transfer_tickets').execute();
      await db.schema.dropTable('mcrealm_world_leases').execute();
      await db.schema.dropTable('mcrealm_instances').execute();
    },
  };
}
