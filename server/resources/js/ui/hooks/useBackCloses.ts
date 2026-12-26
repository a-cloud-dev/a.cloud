import { useEffect, useLayoutEffect, useRef } from 'react'
import { lastStep, watchSteps } from '../dom/historySteps'

const MARK = 'acloudOverlay'

type Layer = { popped: boolean; close: () => void }

const layers: Layer[] = []
let ownSteps = 0

export type BackGuard = { asks: (url: URL) => boolean; ask: (leave: () => void) => void }

let guards: readonly BackGuard[] = []
let returned = () => {}
let isPassing = false

const marked = (state: unknown): boolean => typeof state === 'object' && state !== null && MARK in state

function returnAndAsk(guard: BackGuard): void {
  const step = lastStep()
  ownSteps += 1
  returned = () =>
    guard.ask(() => {
      isPassing = true
      history.go(step)
    })
  history.go(-step)
}

function cameBack(): void {
  ownSteps -= 1
  if (ownSteps > 0) return
  const run = returned
  returned = () => {}
  run()
}

function onBack(event: PopStateEvent): void {
  const top = layers.at(-1)
  const guard = guards.find(({ asks }) => asks(new URL(location.href)))
  if (ownSteps > 0) {
    cameBack()
  } else if (top !== undefined && !marked(event.state)) {
    top.popped = true
    top.close()
  } else if (isPassing || guard === undefined) {
    isPassing = false
    return
  } else returnAndAsk(guard)
  event.stopImmediatePropagation()
}

export function askBeforeBack(guard: BackGuard): () => void {
  guards = [...guards, guard]
  return () => {
    guards = guards.filter((other) => other !== guard)
  }
}

export function watchBack(): void {
  watchSteps()
  window.addEventListener('popstate', onBack)
}

export function useBackCloses(open: boolean, close: () => void): void {
  const closeRef = useRef(close)
  useLayoutEffect(() => {
    closeRef.current = close
  })
  useEffect(() => {
    if (!open) return
    const layer: Layer = { popped: false, close: () => closeRef.current() }
    const state: unknown = history.state
    history.pushState({ ...(typeof state === 'object' ? state : {}), [MARK]: true }, '')
    layers.push(layer)
    return () => {
      layers.splice(layers.indexOf(layer), 1)
      if (layer.popped || !marked(history.state)) return
      ownSteps += 1
      history.back()
    }
  }, [open])
}
