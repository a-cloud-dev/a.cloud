import { useReducer, useRef } from 'react'
import { useT } from '@/i18n'
import { failureText, wasDropped } from '@/i18n/serverErrors'

type State<T> = { result: T | null; error: string | null; busy: boolean }
type Move<T> = { kind: 'start' } | { kind: 'done'; result: T } | { kind: 'fail'; error: string } | { kind: 'reset' }

function reduce<T>(state: State<T>, move: Move<T>): State<T> {
  switch (move.kind) {
    case 'start':
      return { ...state, error: null, busy: true }
    case 'done':
      return { result: move.result, error: null, busy: false }
    case 'fail':
      return { result: null, error: move.error, busy: false }
    case 'reset':
      return { result: null, error: null, busy: false }
  }
}

export function useRequest<T = void>() {
  const t = useT()
  const latest = useRef(0)
  const [state, dispatch] = useReducer<State<T>, [Move<T>]>(reduce, { result: null, error: null, busy: false })
  async function run(task: () => Promise<T>): Promise<void> {
    const mine = ++latest.current
    dispatch({ kind: 'start' })
    try {
      const result = await task()
      if (mine === latest.current) dispatch({ kind: 'done', result })
    } catch (failure) {
      if (mine === latest.current) dispatch(wasDropped(failure) ? { kind: 'reset' } : { kind: 'fail', error: failureText(t, failure) })
    }
  }
  const reset = () => {
    latest.current += 1
    dispatch({ kind: 'reset' })
  }
  return { ...state, run, reset }
}
