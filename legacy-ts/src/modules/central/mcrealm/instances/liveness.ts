/** An instance whose last heartbeat is older than this is treated as gone. */
export const HEARTBEAT_STALE_MS = 30_000;

/** Whether an instance that last beat at `heartbeatAt` still counts as running at `now`. */
export function isAlive(heartbeatAt: string, now: Date): boolean {
  return now.getTime() - new Date(heartbeatAt).getTime() < HEARTBEAT_STALE_MS;
}

/** Whether a lease still binds its world: unexpired, and its holder still beating. */
export function leaseBinds(lease: { expires_at: string }, holderHeartbeatAt: string, now: Date): boolean {
  return new Date(lease.expires_at).getTime() > now.getTime() && isAlive(holderHeartbeatAt, now);
}

/** An instance as placement weighs it. */
export interface Candidate {
  server_id: string;
  heartbeat_at: string;
  max_worlds: number;
  loaded_worlds: number;
}

/**
 * The instance a world nobody has loaded should load on: alive, with room,
 * and the fewest worlds loaded; ties go to the lowest server id so every
 * caller picks the same one. Undefined when no instance has room.
 */
export function pickInstance<C extends Candidate>(candidates: readonly C[], now: Date): C | undefined {
  return candidates
    .filter((c) => isAlive(c.heartbeat_at, now) && c.loaded_worlds < c.max_worlds)
    .sort((a, b) => a.loaded_worlds - b.loaded_worlds || a.server_id.localeCompare(b.server_id))[0];
}
