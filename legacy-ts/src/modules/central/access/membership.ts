import type { RuleAccount } from './decision.js';

/** Reads the membership type an account holds at a moment, if any. */
export interface MembershipLookup {
  activeType(account: RuleAccount, at: Date): Promise<string | null>;
}

