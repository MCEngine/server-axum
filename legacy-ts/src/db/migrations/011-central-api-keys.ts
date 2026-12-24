import { sql, type Kysely } from 'kysely';
import type { Migration } from 'kysely/migration';
import type { DialectTypes } from '../types.js';

/**
 * Scoped, post-quantum API keys for the central plugin routes.
 *
 * Each key is an ML-DSA-65 key pair (FIPS 204). Only the public key is stored,
 * so neither a leaked database row nor a captured request is a credential.
 * `scopes` is a comma separated list of route families
 * (`mcrealm,mcmultiverse`) or `*` for every family.
 */
export function migration011CentralApiKeys(t: DialectTypes): Migration {
  const ts = sql.raw(t.timestamp);
  return {
    async up(db: Kysely<unknown>): Promise<void> {
      await db.schema
        .createTable('central_api_keys')
        .addColumn('id', 'varchar(36)', (c) => c.primaryKey())
        .addColumn('name', 'varchar(64)', (c) => c.notNull().unique())
        .addColumn('public_key', sql.raw(t.text), (c) => c.notNull())
        .addColumn('scopes', 'varchar(255)', (c) => c.notNull())
        .addColumn('created_at', ts, (c) => c.notNull())
        .addColumn('last_used_at', ts)
        .addColumn('revoked_at', ts)
        .execute();
    },

    async down(db: Kysely<unknown>): Promise<void> {
      await db.schema.dropTable('central_api_keys').execute();
    },
  };
}
