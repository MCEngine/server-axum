import type { Kysely } from 'kysely';
import type { Database } from '../../../db/schema.js';
import type { MembershipLookup } from '../access/index.js';
import type { AccountKey } from '../accountParams.js';
import { ensureAccountIn } from './repository.js';

/** An account's membership as stored, expired or not. */
export interface Membership {
  account_type: string;
  account_uuid: string;
  membership_type: string;
  expires_at: string | null;
  updated_at: string;
}

export interface MembershipInput {
  membership_type: string;
  expires_at: string | null;
}

/** Reads and writes `universe_account_membership`, and answers access checks from it. */
export interface MembershipRepository extends MembershipLookup {
  membership(key: AccountKey): Promise<Membership | undefined>;
  /** Sets the account's membership, creating the account when absent. */
  setMembership(key: AccountKey, input: MembershipInput, at: string): Promise<Membership>;
  clearMembership(key: AccountKey): Promise<boolean>;
}

/** Whether a stored membership still counts at `at`. */
export function isActive(membership: Pick<Membership, 'expires_at'>, at: Date): boolean {
  return membership.expires_at === null || new Date(membership.expires_at).getTime() > at.getTime();
}

export function createMembershipRepository(db: Kysely<Database>): MembershipRepository {
  const read = (key: AccountKey) =>
    db
      .selectFrom('universe_account_membership')
      .select(['account_type', 'account_uuid', 'membership_type', 'expires_at', 'updated_at'])
      .where('account_type', '=', key.accountType)
      .where('account_uuid', '=', key.accountUuid)
      .executeTakeFirst();

  return {
    membership: read,

    setMembership: (key, input, at) =>
      db.transaction().execute(async (trx) => {
        await ensureAccountIn(trx, key, at);
        const held = await trx
          .selectFrom('universe_account_membership')
          .select('account_type')
          .where('account_type', '=', key.accountType)
          .where('account_uuid', '=', key.accountUuid)
          .executeTakeFirst();
        const values = { membership_type: input.membership_type, expires_at: input.expires_at, updated_at: at };
        if (held === undefined) {
          await trx
            .insertInto('universe_account_membership')
            .values({ account_type: key.accountType, account_uuid: key.accountUuid, ...values, created_at: at })
            .execute();
        } else {
          await trx
            .updateTable('universe_account_membership')
            .set(values)
            .where('account_type', '=', key.accountType)
            .where('account_uuid', '=', key.accountUuid)
            .execute();
        }
        return { account_type: key.accountType, account_uuid: key.accountUuid, ...values };
      }),

    clearMembership: async (key) => {
      const result = await db
        .deleteFrom('universe_account_membership')
        .where('account_type', '=', key.accountType)
        .where('account_uuid', '=', key.accountUuid)
        .executeTakeFirst();
      return Number(result.numDeletedRows) > 0;
    },

    activeType: async (account, at) => {
      const held = await read({ accountType: account.account_type, accountUuid: account.account_uuid });
      return held !== undefined && isActive(held, at) ? held.membership_type : null;
    },
  };
}
