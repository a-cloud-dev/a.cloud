import type { ChatMedia } from '@/types/api'

export type Attached = { mediaId: string; media: ChatMedia }

export type UploadState = { status: 'idle' } | { status: 'uploading'; file: File; percent: number } | { status: 'failed'; file: File } | { status: 'done'; attached: Attached }

export type UploadAction = { type: 'start'; file: File } | { type: 'progress'; file: File; percent: number } | { type: 'fail'; file: File } | { type: 'done'; file: File; attached: Attached } | { type: 'remove' }

export const NO_UPLOAD: UploadState = { status: 'idle' }

function isRunning(state: UploadState, file: File): boolean {
  return state.status === 'uploading' && state.file === file
}

export function uploadReducer(state: UploadState, action: UploadAction): UploadState {
  switch (action.type) {
    case 'start':
      return { status: 'uploading', file: action.file, percent: 0 }
    case 'progress':
      return isRunning(state, action.file) ? { status: 'uploading', file: action.file, percent: action.percent } : state
    case 'fail':
      return isRunning(state, action.file) ? { status: 'failed', file: action.file } : state
    case 'done':
      return isRunning(state, action.file) ? { status: 'done', attached: action.attached } : state
    case 'remove':
      return NO_UPLOAD
  }
}
