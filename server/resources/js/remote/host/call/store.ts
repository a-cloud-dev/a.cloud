import { useSyncExternalStore } from 'react'

export type CallEvent = { name: 'joined' | 'left' | 'ended' } | { name: 'people'; names: string[] }

export type CallRequest = { plugin: string; room: string; title: string; to: string | null }

type Listener = (event: CallEvent) => void

export type RunningCall = CallRequest & { isJoined: boolean; names: string[] }

let current: RunningCall | null = null
let listener: Listener | null = null
const watchers = new Set<() => void>()

function publish(next: RunningCall | null) {
  current = next
  watchers.forEach((watcher) => watcher())
}

const same = (call: RunningCall, request: CallRequest) => call.plugin === request.plugin && call.room === request.room

export function openCall(request: CallRequest, heard: Listener): () => void {
  const detach = () => {
    if (listener === heard) listener = null
  }
  if (current && !same(current, request) && current.isJoined) {
    heard({ name: 'ended' })
    return detach
  }
  listener = heard
  if (!current || !same(current, request)) {
    publish({ ...request, isJoined: false, names: [] })
  } else if (current.isJoined) {
    heard({ name: 'joined' })
    heard({ name: 'people', names: current.names })
  }
  return detach
}

export function report(event: CallEvent) {
  if (!current) return
  if (event.name === 'joined') {
    if (current.isJoined) return
    publish({ ...current, isJoined: true })
  }
  if (event.name === 'people') publish({ ...current, names: event.names })
  listener?.(event)
}

export function closeCall() {
  report({ name: 'left' })
  listener = null
  publish(null)
}

export const isCallRunning = () => current?.isJoined === true

const subscribe = (watcher: () => void) => {
  watchers.add(watcher)
  return () => watchers.delete(watcher)
}

export const useRunningCall = () => useSyncExternalStore(subscribe, () => current, () => null)
