import type { SearchEmbeddingSettings, SearchKind, UpdateSearchEmbeddings } from '@/types/api'

export const SAFE_KINDS: readonly SearchKind[] = ['file', 'event', 'contact', 'person']
export const SENSITIVE_KINDS: readonly SearchKind[] = ['mail', 'chat']

export type Draft = { enabled: boolean; remote: boolean; endpoint: string; model: string; rerank: boolean }

export function draftOf(saved: SearchEmbeddingSettings): Draft {
  return { enabled: saved.enabled, remote: saved.remote, endpoint: saved.endpoint, model: saved.model, rerank: saved.rerank }
}

export function needsConfirmation(saved: SearchEmbeddingSettings, draft: Draft): boolean {
  if (!draft.enabled || !draft.remote) return false
  return !saved.remote || saved.confirmedBy === null || saved.endpoint !== draft.endpoint.trim()
}

export function isReady(draft: Draft): boolean {
  return !draft.enabled || !draft.remote || (draft.endpoint.trim() !== '' && draft.model.trim() !== '')
}

export function requestOf(draft: Draft, confirmRemote: boolean, kinds: SearchKind[] | null): UpdateSearchEmbeddings {
  const remote = draft.enabled && draft.remote
  return {
    enabled: draft.enabled,
    remote,
    endpoint: remote ? draft.endpoint.trim() : '',
    model: remote ? draft.model.trim() : '',
    rerank: draft.enabled && draft.rerank,
    confirmRemote,
    kinds,
  }
}

export function startingKinds(saved: SearchEmbeddingSettings): SearchKind[] {
  return saved.kinds.length > 0 ? [...saved.kinds] : [...SAFE_KINDS]
}

export function toggled(kinds: readonly SearchKind[], kind: SearchKind): SearchKind[] {
  return kinds.includes(kind) ? kinds.filter((entry) => entry !== kind) : [...kinds, kind]
}
