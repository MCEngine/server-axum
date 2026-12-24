import type { Clock } from '../../../lib/clock.js';

/** Refuses a signed request that is stale, from the future, or already seen. */
export interface ReplayGuard {
  /** True when the request is fresh and its nonce is new; records the nonce. */
  admit(keyId: string, nonce: string, timestamp: number): boolean;
}

/**
 * Accepts timestamps within `windowMs` of now and remembers each nonce for
 * twice that long, after which the timestamp check alone refuses a replay.
 * Expired nonces are dropped as new ones arrive, so memory is bounded by the
 * requests of one window, which the rate limit bounds in turn.
 */
export function createReplayGuard(windowMs: number, clock: Clock): ReplayGuard {
  const seen = new Map<string, number>();

  const forgetExpired = (now: number) => {
    for (const [nonce, expires] of seen) {
      if (expires > now) break;
      seen.delete(nonce);
    }
  };

  return {
    admit: (keyId, nonce, timestamp) => {
      const now = clock.now().getTime();
      if (Math.abs(now - timestamp) > windowMs) return false;
      forgetExpired(now);
      const id = `${keyId}:${nonce}`;
      if (seen.has(id)) return false;
      seen.set(id, now + 2 * windowMs);
      return true;
    },
  };
}
