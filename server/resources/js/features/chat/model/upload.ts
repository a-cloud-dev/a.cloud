import type { ChatMedia } from '@/types/api'

export type Attached = { mediaId: string; media: ChatMedia }

export type UploadState = { status: 'idle' } | { status: 'uploading'; file: File; percent: number } | { status: 'failed'; file: File } | { status: 'done'; attached: Attached }

export type UploadAction = { type: 'start'; file: File } | { type: 'progress'; percent: number } | { type: 'fail' } | { type: 'done'; attached: Attached } | { type: 'remove' }

export const NO_UPLOAD: UploadState = { status: 'idle' }

export function uploadReducer(state: UploadState, action: UploadAction): UploadState {
  switch (action.type) {
    case 'start':
      return { status: 'uploading', file: action.file, percent: 0 }
    case 'progress':
      return state.status === 'uploading' ? { ...state, percent: action.percent } : state
    case 'fail':
      return state.status === 'uploading' ? { status: 'failed', file: state.file } : state
    case 'done':
      return state.status === 'uploading' ? { status: 'done', attached: action.attached } : state
    case 'remove':
      return NO_UPLOAD
  }
}
