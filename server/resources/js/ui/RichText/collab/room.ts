export type CollabMember = { member: string; person: string; name: string; state: string | null }

export type CollabOp = { seq: number; batch: string; data: string }

export type CollabMessage =
  | { t: 'joined'; member: string; version: number; write: boolean; snapshot: { version: number; data: string | null } | null; ops: CollabOp[] }
  | { t: 'ops'; ops: CollabOp[] }
  | { t: 'presence'; members: CollabMember[] }
  | { t: 'signal' }
  | { t: 'rights'; write: boolean }
  | { t: 'closed'; reason: 'revoked' | 'updated' | 'reverted' | 'full' }

export type CollabRoom = {
  send: (after: number, ops: readonly string[], batch: string) => Promise<{ outcome: 'stored' | 'behind' | 'full'; version: number }>
  presence: (state: string) => Promise<void>
  hurry: (after: number, ops: readonly string[], batch: string) => void
  snapshot: (version: number, data: string) => Promise<boolean>
  leave: () => void
}

export type CollabJoin = (listener: (message: CollabMessage) => void) => CollabRoom
