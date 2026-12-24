import type { Kysely } from 'kysely';
import type { Database } from '../../../../db/schema.js';
import { isAlive, leaseBinds } from './liveness.js';

/** Where a world is loaded: the holder's id and transfer address. */
export interface WorldLocation {
  world_id: string;
  server_id: string;
  host: string;
  port: number;
  expires_at: string;
}

export type LeaseResult =
  | { granted: true; expires_at: string }
  | { granted: false; reason: 'held'; holder: WorldLocation }
  | { granted: false; reason: 'instance_full' | 'instance_unknown' | 'world_not_found' };

/** Every query behind `mcrealm_world_leases`. */
export interface LeaseRepository {
  /**
   * Takes or renews a world's lease for one instance, in one transaction:
   * granted when free, already this instance's, expired, or held by an
   * instance that stopped beating; refused when another instance holds it or
   * this one is at its `max_worlds`.
   */
  acquire(worldId: string, serverId: string, ttlMs: number, now: Date): Promise<LeaseResult>;
  /** Releases a lease this instance holds; false otherwise. */
  release(worldId: string, serverId: string): Promise<boolean>;
  /** The instance a world is loaded on now, if any. */
  locate(worldId: string, now: Date): Promise<WorldLocation | undefined>;
}

type Db = Kysely<Database>;

function holderOf(db: Db, worldId: string) {
  return db
    .selectFrom('mcrealm_world_leases as l')
    .innerJoin('mcrealm_instances as i', 'i.server_id', 'l.server_id')
    .select(['l.world_id', 'l.server_id', 'i.host', 'i.port', 'l.expires_at', 'i.heartbeat_at'])
    .where('l.world_id', '=', worldId)
    .executeTakeFirst();
}

export function createLeaseRepository(db: Db): LeaseRepository {
  return {
    acquire: (worldId, serverId, ttlMs, now) =>
      db.transaction().execute(async (trx): Promise<LeaseResult> => {
        const at = now.toISOString();
        const expires = new Date(now.getTime() + ttlMs).toISOString();
        if ((await trx.selectFrom('universe_worlds').select('id').where('id', '=', worldId).executeTakeFirst()) === undefined) {
          return { granted: false, reason: 'world_not_found' };
        }
        const self = await trx.selectFrom('mcrealm_instances').select(['max_worlds', 'heartbeat_at']).where('server_id', '=', serverId).executeTakeFirst();
        if (self === undefined || !isAlive(self.heartbeat_at, now)) return { granted: false, reason: 'instance_unknown' };

        const held = await holderOf(trx, worldId);
        if (held !== undefined && held.server_id === serverId) {
          await trx.updateTable('mcrealm_world_leases').set({ expires_at: expires }).where('world_id', '=', worldId).execute();
          return { granted: true, expires_at: expires };
        }
        if (held !== undefined && leaseBinds(held, held.heartbeat_at, now)) {
          const { heartbeat_at: _beat, ...holder } = held;
          return { granted: false, reason: 'held', holder };
        }
        const loaded = await trx
          .selectFrom('mcrealm_world_leases')
          .select((eb) => eb.fn.countAll<number>().as('n'))
          .where('server_id', '=', serverId)
          .where('expires_at', '>', at)
          .executeTakeFirstOrThrow();
        if (Number(loaded.n) >= self.max_worlds) return { granted: false, reason: 'instance_full' };

        await trx.deleteFrom('mcrealm_world_leases').where('world_id', '=', worldId).execute();
        await trx
          .insertInto('mcrealm_world_leases')
          .values({ world_id: worldId, server_id: serverId, acquired_at: at, expires_at: expires })
          .execute();
        return { granted: true, expires_at: expires };
      }),

    release: async (worldId, serverId) => {
      const result = await db
        .deleteFrom('mcrealm_world_leases')
        .where('world_id', '=', worldId)
        .where('server_id', '=', serverId)
        .executeTakeFirst();
      return Number(result.numDeletedRows) > 0;
    },

    locate: async (worldId, now) => {
      const held = await holderOf(db, worldId);
      if (held === undefined || !leaseBinds(held, held.heartbeat_at, now)) return undefined;
      const { heartbeat_at: _beat, ...location } = held;
      return location;
    },
  };
}
