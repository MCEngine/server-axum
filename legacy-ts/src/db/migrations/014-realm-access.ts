import { sql, type Kysely } from 'kysely';
import type { Migration } from 'kysely/migration';
import type { DialectTypes } from '../types.js';

/**
 * Realms open and close instead of being deleted, and carry access rules in
 * the same shape as worlds (`require`, `allow`, `deny`).
 */
export function migration014RealmAccess(t: DialectTypes): Migration {
  const ts = sql.raw(t.timestamp);
  return {
    async up(db: Kysely<unknown>): Promise<void> {
      await db.schema
        .alterTable('mcrealm_realm_property')
        .addColumn('status', 'varchar(16)', (c) => c.notNull().defaultTo('open'))
        .execute();

      await db.schema
        .createTable('mcrealm_realm_access')
        .addColumn('id', 'varchar(36)', (c) => c.primaryKey())
        .addColumn('realm_id', 'varchar(36)', (c) => c.notNull().references('mcrealm_realms.id').onDelete('cascade'))
        .addColumn('rule', 'varchar(16)', (c) => c.notNull())
        .addColumn('membership_type', 'varchar(50)')
        .addColumn('account_type', 'varchar(50)')
        .addColumn('account_uuid', 'varchar(36)')
        .addColumn('created_at', ts, (c) => c.notNull())
        .execute();

      await db.schema.createIndex('ix_mcrealm_realm_access_realm').on('mcrealm_realm_access').column('realm_id').execute();
    },

    async down(db: Kysely<unknown>): Promise<void> {
      await db.schema.dropTable('mcrealm_realm_access').execute();
      await db.schema.alterTable('mcrealm_realm_property').dropColumn('status').execute();
    },
  };
}
