import type { CallAction } from './types'

type Place = 'title' | 'top' | 'bar'

export function actionsAt(actions: readonly CallAction[], place: Place): CallAction[] {
  return actions.filter((action) => (action.places ?? ['bar']).includes(place))
}

export function actionKeys(actions: readonly CallAction[]): Record<string, () => void> {
  return Object.fromEntries(actions.flatMap((action) => (action.hotkey ? [[action.hotkey, action.onRun]] : [])))
}

export function badgeText(count: number): string {
  return count > 99 ? '99+' : String(count)
}
