import type { MessageKey } from '@/i18n'
import type { FileEntry } from '@/types/api'

export type UploadStatus = 'queued' | 'uploading' | 'done' | 'error' | 'conflict' | 'cancelled'
export type UploadError = string | { key: MessageKey }
export type ConflictChoice = 'rename' | 'replace'

export type UploadItem = {
  id: number
  name: string
  size: number
  mime: string
  parentId: number
  dirs: readonly string[]
  status: UploadStatus
  loaded: number
  errorMessage: UploadError | null
  choice: ConflictChoice | null
  entry: FileEntry | null
}

export type NewUpload = { name: string; size: number; mime: string; dirs: readonly string[] }

export type QueueState = { items: readonly UploadItem[]; nextId: number }

export type QueueEvent =
  | { type: 'add'; files: readonly NewUpload[]; parentId: number }
  | { type: 'start'; id: number }
  | { type: 'progress'; id: number; loaded: number }
  | { type: 'done'; id: number; entry: FileEntry }
  | { type: 'failed'; id: number; message: UploadError }
  | { type: 'conflict'; id: number }
  | { type: 'aborted'; id: number }
  | { type: 'cancel'; id: number }
  | { type: 'retry'; id: number }
  | { type: 'resolve'; id: number; choice: ConflictChoice }
  | { type: 'clearFinished' }

export const emptyQueue: QueueState = { items: [], nextId: 1 }

export const isActive = (item: UploadItem): boolean => item.status === 'queued' || item.status === 'uploading'
export const isOpen = (item: UploadItem): boolean => isActive(item) || item.status === 'conflict'

function patch(state: QueueState, id: number, update: (item: UploadItem) => UploadItem): QueueState {
  return { ...state, items: state.items.map((item) => (item.id === id ? update(item) : item)) }
}

function when(state: QueueState, id: number, statuses: readonly UploadStatus[], update: (item: UploadItem) => UploadItem): QueueState {
  const item = state.items.find((candidate) => candidate.id === id)
  if (!item || !statuses.includes(item.status)) return state
  return patch(state, id, update)
}

export function reduce(state: QueueState, event: QueueEvent): QueueState {
  switch (event.type) {
    case 'add': {
      const created = event.files.map((file, index): UploadItem => ({
        id: state.nextId + index,
        name: file.name,
        size: file.size,
        mime: file.mime,
        parentId: event.parentId,
        dirs: file.dirs,
        status: 'queued',
        loaded: 0,
        errorMessage: null,
        choice: null,
        entry: null,
      }))
      return { items: [...state.items, ...created], nextId: state.nextId + created.length }
    }
    case 'start':
      return when(state, event.id, ['queued'], (item) => ({ ...item, status: 'uploading', loaded: 0 }))
    case 'progress':
      return when(state, event.id, ['uploading'], (item) => ({ ...item, loaded: Math.min(item.size, event.loaded) }))
    case 'done':
      return when(state, event.id, ['uploading'], (item) => ({ ...item, status: 'done', loaded: item.size, entry: event.entry }))
    case 'failed':
      return when(state, event.id, ['uploading', 'queued'], (item) => ({ ...item, status: 'error', errorMessage: event.message }))
    case 'conflict':
      return when(state, event.id, ['uploading'], (item) => ({ ...item, status: 'conflict' }))
    case 'aborted':
      return when(state, event.id, ['uploading', 'queued'], (item) => ({ ...item, status: 'cancelled' }))
    case 'cancel':
      return when(state, event.id, ['queued', 'conflict', 'error'], (item) => ({ ...item, status: 'cancelled' }))
    case 'retry':
      return when(state, event.id, ['error', 'cancelled'], (item) => ({ ...item, status: 'queued', loaded: 0, errorMessage: null, choice: null }))
    case 'resolve':
      return when(state, event.id, ['conflict'], (item) => ({ ...item, status: 'queued', loaded: 0, choice: event.choice }))
    case 'clearFinished':
      return { ...state, items: state.items.filter(isOpen) }
  }
}

export function nextQueued(state: QueueState): UploadItem | undefined {
  return state.items.find((item) => item.status === 'queued')
}

export function uploadingCount(state: QueueState): number {
  return state.items.filter((item) => item.status === 'uploading').length
}
