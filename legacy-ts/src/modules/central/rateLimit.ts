import type { RequestHandler } from 'express';
import { errors } from '../../errors.js';
import type { Clock } from '../../lib/clock.js';
import { CALLER_LOCAL } from './guard.js';
import type { CentralCaller } from './keys/index.js';

export type LimitDecision = { allowed: true } | { allowed: false; retryAfterSeconds: number };

/** Counts requests per caller in fixed windows. */
export interface WindowLimiter {
  take(callerId: string): LimitDecision;
}

/**
 * A fixed window counter. Every count is dropped when the window rolls over,
 * so memory never grows past one window of callers.
 */
export function createWindowLimiter(limit: number, windowMs: number, clock: Clock): WindowLimiter {
  let windowStart = 0;
  let counts = new Map<string, number>();
  return {
    take: (callerId) => {
      const now = clock.now().getTime();
      if (now - windowStart >= windowMs) {
        windowStart = now - (now % windowMs);
        counts = new Map();
      }
      const used = (counts.get(callerId) ?? 0) + 1;
      counts.set(callerId, used);
      if (used <= limit) return { allowed: true };
      return { allowed: false, retryAfterSeconds: Math.max(1, Math.ceil((windowStart + windowMs - now) / 1000)) };
    },
  };
}

/** Refuses a caller past its limit with a 429. Runs after `requireCentralKey`. */
export function rateLimitCentral(limiter: WindowLimiter): RequestHandler {
  return (_req, res, next) => {
    const caller = res.locals[CALLER_LOCAL] as CentralCaller;
    const decision = limiter.take(caller.id);
    if (decision.allowed) {
      next();
      return;
    }
    res.setHeader('Retry-After', String(decision.retryAfterSeconds));
    next(errors.tooManyRequests(decision.retryAfterSeconds));
  };
}
