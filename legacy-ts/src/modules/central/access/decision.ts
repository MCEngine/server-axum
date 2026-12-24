/** An account as access rules name it. */
export interface RuleAccount {
  account_type: string;
  account_uuid: string;
}

/**
 * One access rule on a world or a realm: `require` lets in holders of a
 * membership type, `allow` and `deny` name one account.
 */
export type AccessRule =
  | { rule: 'require'; membership_type: string }
  | ({ rule: 'allow' | 'deny' } & RuleAccount);

export type AccessDecision =
  | { allowed: true; via: 'open' | 'allowed' | 'membership' }
  | { allowed: false; reason: 'closed' | 'denied' | 'membership_required'; required_membership: string[] };

export interface AccessQuestion {
  /** Whether the world or realm is open. */
  open: boolean;
  rules: readonly AccessRule[];
  account: RuleAccount;
  /** The account's active membership type, or null. */
  membership: string | null;
}

const names = (rule: AccessRule, account: RuleAccount): boolean =>
  rule.rule !== 'require' && rule.account_type === account.account_type && rule.account_uuid === account.account_uuid;

/**
 * Decides one access question. A closed subject refuses everyone; a deny
 * entry beats everything else; an allow entry beats the membership
 * requirement; with no `require` rule the subject is open to all.
 */
export function decideAccess(q: AccessQuestion): AccessDecision {
  const required = q.rules.flatMap((r) => (r.rule === 'require' ? [r.membership_type] : []));
  if (!q.open) return { allowed: false, reason: 'closed', required_membership: required };
  if (q.rules.some((r) => r.rule === 'deny' && names(r, q.account))) {
    return { allowed: false, reason: 'denied', required_membership: required };
  }
  if (q.rules.some((r) => r.rule === 'allow' && names(r, q.account))) return { allowed: true, via: 'allowed' };
  if (required.length === 0) return { allowed: true, via: 'open' };
  if (q.membership !== null && required.includes(q.membership)) return { allowed: true, via: 'membership' };
  return { allowed: false, reason: 'membership_required', required_membership: required };
}
