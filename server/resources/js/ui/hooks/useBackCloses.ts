import { useEffect, useLayoutEffect, useRef } from 'react'

const MARK = 'acloudOverlay'

type Layer = { popped: boolean; close: () => void }

const layers: Layer[] = []
let ownSteps = 0

const marked = (state: unknown): boolean => typeof state === 'object' && state !== null && MARK in state

function onBack(event: PopStateEvent): void {
  const top = layers.at(-1)
  if (ownSteps > 0) {
    ownSteps -= 1
  } else if (top !== undefined && !marked(event.state)) {
    top.popped = true
    top.close()
  } else return
  event.stopImmediatePropagation()
}

export function watchBack(): void {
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
