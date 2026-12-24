import { sql, type Kysely, type Transaction } from 'kysely';
import type { Database } from '../../../../db/schema.js';

export interface InstanceInput {
  name: string;
  host: string;
  port: number;
  max_worlds: number;
}

/** A registered instance with how many worlds it holds a binding lease on. */
export interface Instance extends InstanceInput {
  server_id: string;
  heartbeat_at: string;
  loaded_worlds: number;
}

/** Every query behind `mcrealm_instances`. */
export interface InstanceRepository {
  /** Creates or updates an instance and counts as a heartbeat. */
  register(serverId: string, input: InstanceInput, at: string): Promise<Instance>;
  /** False when the instance is not registered. */
  heartbeat(serverId: string, at: string): Promise<boolean>;
  /** Removes an instance, releasing its leases and tickets. */
  deregister(serverId: string): Promise<boolean>;
  instance(serverId: string, at: string): Promise<Instance | undefined>;
  /** Every instance, by name, counting only leases unexpired at `at`. */
  instances(at: string): Promise<Instance[]>;
}

type Db = Kysely<Database> | Transaction<Database>;

export function createInstanceRepository(db: Kysely<Database>): InstanceRepository {
  const query = (q: Db, at: string) =>
    q
      .selectFrom('mcrealm_instances as i')
      .select([
        'i.server_id',
        'i.name',
        'i.host',
        'i.port',
        'i.max_worlds',
        'i.heartbeat_at',
        (eb) =>
          eb
            .selectFrom('mcrealm_world_leases as l')
            .select(sql<number>`count(*)`.as('n'))
            .whereRef('l.server_id', '=', 'i.server_id')
            .where('l.expires_at', '>', at)
            .as('loaded_worlds'),
      ]);

  const read = async (q: Db, serverId: string, at: string) => {
    const row = await query(q, at).where('i.server_id', '=', serverId).executeTakeFirst();
    return row === undefined ? undefined : { ...row, loaded_worlds: Number(row.loaded_worlds) };
  };

  return {
    register: (serverId, input, at) =>
      db.transaction().execute(async (trx) => {
        const held = await trx.selectFrom('mcrealm_instances').select('server_id').where('server_id', '=', serverId).executeTakeFirst();
        if (held === undefined) {
          await trx
            .insertInto('mcrealm_instances')
            .values({ server_id: serverId, ...input, heartbeat_at: at, created_at: at, updated_at: at })
            .execute();
        } else {
          await trx
            .updateTable('mcrealm_instances')
            .set({ ...input, heartbeat_at: at, updated_at: at })
            .where('server_id', '=', serverId)
            .execute();
        }
        return (await read(trx, serverId, at))!;
      }),

    heartbeat: async (serverId, at) => {
      const result = await db.updateTable('mcrealm_instances').set({ heartbeat_at: at }).where('server_id', '=', serverId).executeTakeFirst();
      return Number(result.numUpdatedRows) > 0;
    },

    deregister: async (serverId) => {
      const result = await db.deleteFrom('mcrealm_instances').where('server_id', '=', serverId).executeTakeFirst();
      return Number(result.numDeletedRows) > 0;
    },

    instance: (serverId, at) => read(db, serverId, at),

    instances: async (at) => (await query(db, at).orderBy('i.name').execute()).map((r) => ({ ...r, loaded_worlds: Number(r.loaded_worlds) })),
  };
}
