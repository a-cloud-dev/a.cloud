import type { Dispatch } from 'react'
import { useHotkeys } from '@/ui/hooks/useHotkeys'
import type { CalendarEnv } from '../state/env'
import { stepAnchor, type ViewKind } from '../state/range'
import type { ViewAction, ViewState } from '../state/viewState'
import type { CalendarModel } from './useCalendarModel'
import type { createActions } from './pageActions'

type Params = {
  env: CalendarEnv
  view: ViewState
  dispatch: Dispatch<ViewAction>
  model: CalendarModel
  actions: ReturnType<typeof createActions>
  centre: () => { x: number; y: number }
}

const VIEW_KEYS: Record<string, ViewKind> = { d: 'day', '4': '4days', w: 'week', '5': 'workweek', m: 'month', y: 'year', a: 'agenda' }

export function usePageKeys({ env, view, dispatch, model, actions, centre }: Params) {
  const modalOpen = view.quick !== null || view.editor !== null || view.scope !== null || view.deleting !== null || view.shortcuts

  useHotkeys((event) => {
    const key = event.key
    if ((event.ctrlKey || event.metaKey) && key.toLowerCase() === 'z') {
      event.preventDefault()
      if (event.shiftKey) env.store.redo()
      else env.store.undo()
      return
    }
    if (event.ctrlKey || event.metaKey || event.altKey) return
    if (key === 'Escape') {
      if (view.popover) dispatch({ type: 'popover', value: null })
      dispatch({ type: 'select', id: null })
      return
    }
    if (modalOpen) return
    const lower = key.toLowerCase()
    const next = VIEW_KEYS[lower]
    if (next) dispatch({ type: 'view', view: next })
    else if (lower === 't') dispatch({ type: 'goto', day: model.today })
    else if (lower === 'j') dispatch({ type: 'goto', day: stepAnchor(view.view, view.anchorDay, 1) })
    else if (lower === 'k') dispatch({ type: 'goto', day: stepAnchor(view.view, view.anchorDay, -1) })
    else if (lower === 'n' || lower === 'c') {
      event.preventDefault()
      const start = (model.days.includes(model.today) ? model.today : view.anchorDay) * 1440 + 9 * 60
      actions.openQuick({ start, end: start + 60, allDay: false }, centre())
    } else if (key === '?') dispatch({ type: 'shortcuts', value: true })
    else if (key === 'Delete' && view.selectedId) {
      const occurrence = model.occurrenceMap.get(view.selectedId)
      if (occurrence && model.editableCalendars.has(occurrence.calendarId)) actions.requestDelete(occurrence)
    }
  })
}
