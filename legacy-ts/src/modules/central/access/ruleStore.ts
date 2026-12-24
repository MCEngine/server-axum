import type { Kysely } from 'kysely';
import type { Database } from '../../../db/schema.js';
import type { AccessRule } from './decision.js';

/** Where one plugin keeps the access rules of one kind of subject. */
export interface RuleTable {
  table: keyof Database;
  /** The column holding the guarded world's or realm's id. */
  subjectColumn: string;
}

export interface AccessRuleStore {
  rules(subjectId: string): Promise<AccessRule[]>;
  /** Adds a rule; false when the same rule is already there. */
  add(subjectId: string, rule: AccessRule, newId: string, at: string): Promise<boolean>;
  /** Removes a rule; false when it was not there. */
  remove(subjectId: string, rule: AccessRule): Promise<boolean>;
  /** Replaces every rule of a subject in one transaction. */
  replace(subjectId: string, rules: readonly AccessRule[], newId: () => string, at: string): Promise<void>;
}

interface Row {
  rule: string;
  membership_type: string | null;
  account_type: string | null;
  account_uuid: string | null;
}

const toRule = (row: Row): AccessRule =>
  row.rule === 'require'
    ? { rule: 'require', membership_type: row.membership_type! }
    : { rule: row.rule as 'allow' | 'deny', account_type: row.account_type!, account_uuid: row.account_uuid! };

const toColumns = (rule: AccessRule): Row =>
  rule.rule === 'require'
    ? { rule: rule.rule, membership_type: rule.membership_type, account_type: null, account_uuid: null }
    : { rule: rule.rule, membership_type: null, account_type: rule.account_type, account_uuid: rule.account_uuid };

/**
 * Access rules keyed by a subject column. The table comes from the plugin, so
 * this works on an untyped view of the database; every value is still bound.
 */
export function createAccessRuleStore(typed: Kysely<Database>, where: RuleTable): AccessRuleStore {
  // Untyped: the table is chosen at runtime from `where`.
  const db = typed as unknown as Kysely<any>;

  const matching = (q: any, subjectId: string, rule: AccessRule) => {
    const c = toColumns(rule);
    let query = q.where(where.subjectColumn, '=', subjectId).where('rule', '=', c.rule);
    for (const column of ['membership_type', 'account_type', 'account_uuid'] as const) {
      const value = c[column];
      query = value === null ? query.where(column, 'is', null) : query.where(column, '=', value);
    }
    return query;
  };

  const insert = (q: Kysely<any>, subjectId: string, rule: AccessRule, id: string, at: string) =>
    q.insertInto(where.table).values({ id, [where.subjectColumn]: subjectId, ...toColumns(rule), created_at: at }).execute();

  return {
    rules: async (subjectId) =>
      (
        await db
          .selectFrom(where.table)
          .select(['rule', 'membership_type', 'account_type', 'account_uuid'])
          .where(where.subjectColumn, '=', subjectId)
          .orderBy('created_at')
          .orderBy('id')
          .execute()
      ).map(toRule),

    add: (subjectId, rule, newId, at) =>
      db.transaction().execute(async (trx) => {
        if ((await matching(trx.selectFrom(where.table).select('id'), subjectId, rule).executeTakeFirst()) !== undefined) return false;
        await insert(trx, subjectId, rule, newId, at);
        return true;
      }),

    remove: async (subjectId, rule) => {
      const result = await matching(db.deleteFrom(where.table), subjectId, rule).executeTakeFirst();
      return Number(result.numDeletedRows) > 0;
    },

    replace: (subjectId, rules, newId, at) =>
      db.transaction().execute(async (trx) => {
        await trx.deleteFrom(where.table).where(where.subjectColumn, '=', subjectId).execute();
        for (const rule of rules) await insert(trx, subjectId, rule, newId(), at);
      }),
  };
}
