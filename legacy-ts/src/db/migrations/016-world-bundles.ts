import { sql, type Kysely } from 'kysely';
import type { Migration } from 'kysely/migration';
import type { DialectTypes } from '../types.js';

/**
 * The latest zipped folder of each MCRealm world, so the next instance to
 * load it can download it. The bytes live in the storage driver under
 * `storage_key`; this row says which object is current.
 */
export function migration016WorldBundles(t: DialectTypes): Migration {
  const ts = sql.raw(t.timestamp);
  return {
    async up(db: Kysely<unknown>): Promise<void> {
      await db.schema
        .createTable('mcrealm_world_bundles')
        .addColumn('world_id', 'varchar(36)', (c) => c.primaryKey().references('universe_worlds.id').onDelete('cascade'))
        .addColumn('storage_key', 'varchar(64)', (c) => c.notNull())
        .addColumn('size_bytes', sql.raw(t.bigint), (c) => c.notNull())
        .addColumn('sha256', 'varchar(64)', (c) => c.notNull())
        .addColumn('uploaded_by', 'varchar(36)', (c) => c.notNull())
        .addColumn('created_at', ts, (c) => c.notNull())
        .addColumn('updated_at', ts, (c) => c.notNull())
        .execute();
    },

    async down(db: Kysely<unknown>): Promise<void> {
      await db.schema.dropTable('mcrealm_world_bundles').execute();
    },
  };
}
