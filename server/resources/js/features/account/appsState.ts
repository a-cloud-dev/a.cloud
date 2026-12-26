import type { CreatedAppToken } from '@/types/api'

export type AppsState = { name: string; app: string; creating: boolean; created: CreatedAppToken | null; error: string | null }

export const initialApps: AppsState = { name: '', app: '', creating: false, created: null, error: null }

export type AppsEvent =
  | { type: 'name'; value: string }
  | { type: 'app'; value: string }
  | { type: 'submit' }
  | { type: 'created'; token: CreatedAppToken }
  | { type: 'failed'; message: string }
  | { type: 'dismiss' }

export function appsReducer(state: AppsState, event: AppsEvent): AppsState {
  switch (event.type) {
    case 'name':
      return { ...state, name: event.value, error: null }
    case 'app':
      return { ...state, app: event.value, error: null }
    case 'submit':
      return state.creating || state.name.trim() === '' ? state : { ...state, creating: true, error: null }
    case 'created':
      return { ...state, name: '', creating: false, created: event.token, error: null }
    case 'failed':
      return { ...state, creating: false, error: event.message }
    case 'dismiss':
      return { ...state, created: null }
  }
}
