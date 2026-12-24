import { createHash, randomBytes } from 'node:crypto';
import type { Kysely } from 'kysely';
import type { Database } from '../../../../db/schema.js';

/** How long a player has to arrive on the target instance. */
export const TICKET_TTL_MS = 30_000;

export interface TransferInput {
  account_type: string;
  account_uuid: string;
  world_id: string;
  target_server_id: string;
}

/** What a consumed ticket says: who arrives, and which world they are going to. */
export interface Transfer {
  account_type: string;
  account_uuid: string;
  world_id: string;
}

export type IssueResult = { ok: true; ticket: string; expires_at: string } | { ok: false; reason: 'world_not_found' | 'instance_unknown' };

/** Single use transfer tickets, kept by their SHA-256. */
export interface TicketRepository {
  issue(input: TransferInput, now: Date): Promise<IssueResult>;
  /**
   * Redeems a ticket on the instance it names, once. Undefined when it is
   * unknown, expired, already used, or meant for another instance.
   */
  consume(ticket: string, serverId: string, now: Date): Promise<Transfer | undefined>;
}

const hashOf = (ticket: string) => createHash('sha256').update(ticket).digest('hex');

export function createTicketRepository(db: Kysely<Database>): TicketRepository {
  return {
    issue: (input, now) =>
      db.transaction().execute(async (trx): Promise<IssueResult> => {
        if ((await trx.selectFrom('universe_worlds').select('id').where('id', '=', input.world_id).executeTakeFirst()) === undefined) {
          return { ok: false, reason: 'world_not_found' };
        }
        const target = await trx.selectFrom('mcrealm_instances').select('server_id').where('server_id', '=', input.target_server_id).executeTakeFirst();
        if (target === undefined) return { ok: false, reason: 'instance_unknown' };
        const at = now.toISOString();
        await trx.deleteFrom('mcrealm_transfer_tickets').where('expires_at', '<=', at).execute();
        const ticket = randomBytes(32).toString('base64url');
        const expires = new Date(now.getTime() + TICKET_TTL_MS).toISOString();
        await trx
          .insertInto('mcrealm_transfer_tickets')
          .values({ ticket_hash: hashOf(ticket), ...input, expires_at: expires, created_at: at })
          .execute();
        return { ok: true, ticket, expires_at: expires };
      }),

    consume: (ticket, serverId, now) =>
      db.transaction().execute(async (trx) => {
        const row = await trx
          .selectFrom('mcrealm_transfer_tickets')
          .select(['account_type', 'account_uuid', 'world_id', 'target_server_id', 'expires_at'])
          .where('ticket_hash', '=', hashOf(ticket))
          .executeTakeFirst();
        if (row === undefined || row.target_server_id !== serverId) return undefined;
        await trx.deleteFrom('mcrealm_transfer_tickets').where('ticket_hash', '=', hashOf(ticket)).execute();
        if (new Date(row.expires_at).getTime() <= now.getTime()) return undefined;
        return { account_type: row.account_type, account_uuid: row.account_uuid, world_id: row.world_id };
      }),
  };
}
