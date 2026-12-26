import type { CollabJoin, CollabMember } from './room'

export type CollabState = { isReady: boolean; canWrite: boolean; closed: 'revoked' | 'updated' | 'full' | null; members: readonly CollabMember[]; self: string; generation: number }

export type CollabOptions = {
  place: string
  join: CollabJoin
  seed: () => Uint8Array
  save: () => void
  caughtUp: () => void
  newName: () => string
  outdated?: () => void
}

export const AT_THE_DOOR: CollabState = { isReady: false, canWrite: false, closed: null, members: [], self: '', generation: 0 }
