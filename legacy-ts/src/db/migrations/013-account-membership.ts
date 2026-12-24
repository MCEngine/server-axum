import { sql, type Kysely } from 'kysely';
import type { Migration } from 'kysely/migration';
import type { DialectTypes } from '../types.js';

/**
 * One membership type per account, with an optional expiry, so access rules
 * can require `premium` without the game server depending on a membership
 * plugin. A row whose `expires_at` has passed counts as no membership.
 */
export function migration013AccountMembership(t: DialectTypes): Migration {
  const ts = sql.raw(t.timestamp);
  return {
    async up(db: Kysely<unknown>): Promise<void> {
      await db.schema
        .createTable('universe_account_membership')
        .addColumn('account_type', 'varchar(50)', (c) => c.notNull())
        .addColumn('account_uuid', 'varchar(36)', (c) => c.notNull())
        .addColumn('membership_type', 'varchar(50)', (c) => c.notNull())
        .addColumn('expires_at', ts)
        .addColumn('created_at', ts, (c) => c.notNull())
        .addColumn('updated_at', ts, (c) => c.notNull())
        .addPrimaryKeyConstraint('pk_universe_account_membership', ['account_type', 'account_uuid'])
        .addForeignKeyConstraint(
          'fk_universe_account_membership_account',
          ['account_type', 'account_uuid'],
          'universe_accounts',
          ['account_type', 'account_uuid'],
          (c) => c.onDelete('cascade'),
        )
        .execute();
    },

    async down(db: Kysely<unknown>): Promise<void> {
      await db.schema.dropTable('universe_account_membership').execute();
    },
  };
}
