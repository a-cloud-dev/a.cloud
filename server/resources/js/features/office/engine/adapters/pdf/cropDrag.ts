import { useSyncExternalStore } from 'react'
import type { EngineSession } from '@/ui/editor/engine/session'
import type { CropInsets, PdfPage } from './types'

export type Point = { x: number; y: number }
export type CropRect = { x: number; y: number; w: number; h: number }
type Edge = keyof CropInsets
const order: Edge[] = ['top', 'right', 'bottom', 'left']

export function visualPage(page: PdfPage) {
  const { mediaW, mediaH, cropInsets } = page
  const turn = ((page.rotation % 360 + 360) % 360) / 90
  if (!(mediaW && mediaH && cropInsets) || !Number.isInteger(turn) || order.some((edge) => Math.abs(cropInsets[edge]) > 0.01)) return null
  const w = turn % 2 ? mediaH : mediaW
  const h = turn % 2 ? mediaW : mediaH
  if (Math.abs(page.w - w) > 0.1 || Math.abs(page.h - h) > 0.1) return null
  const edges = order.map((_, i) => order[(i + 4 - turn) % 4])
  return { w, h, edges }
}

function clamp(n: number) {
  return Math.max(0, Math.min(1, n))
}

export function dragRect(from: Point, to: Point): CropRect {
  const [x, endX] = [clamp(from.x), clamp(to.x)].sort((a, b) => a - b)
  const [y, endY] = [clamp(from.y), clamp(to.y)].sort((a, b) => a - b)
  return { x, y, w: endX - x, h: endY - y }
}

export function cropMargins(page: NonNullable<ReturnType<typeof visualPage>>, rect: CropRect): CropInsets {
  const values = [rect.y * page.h, (1 - rect.x - rect.w) * page.w, (1 - rect.y - rect.h) * page.h, rect.x * page.w]
  const margins: CropInsets = { top: 0, right: 0, bottom: 0, left: 0 }
  page.edges.forEach((edge, i) => { margins[edge] = Math.max(0, Math.round(values[i] * 100) / 100) })
  return margins
}

export function previewRect(page: NonNullable<ReturnType<typeof visualPage>>, margins: CropInsets): CropRect {
  const [t, r, b, l] = page.edges.map((edge) => margins[edge])
  return { x: l / page.w, y: t / page.h, w: 1 - (l + r) / page.w, h: 1 - (t + b) / page.h }
}

type DragMode = {
  owner: string
  index: number
  revision: number
  page: NonNullable<ReturnType<typeof visualPage>>
  rect: CropRect | null
  stage: (margins: CropInsets) => void
  close: () => void
  busy: boolean
}

type Listener = () => void
function channel() {
  let value: DragMode | null = null
  const listeners = new Set<Listener>()
  return {
    read: () => value,
    subscribe: (listener: Listener) => {
      listeners.add(listener)
      return () => { listeners.delete(listener) }
    },
    set: (next: DragMode | null) => {
      value = next
      for (const listener of listeners) listener()
    },
  }
}

const channels = new WeakMap<EngineSession, ReturnType<typeof channel>>()
export function cropChannel(session: EngineSession) {
  const known = channels.get(session)
  if (known) return known
  const made = channel()
  channels.set(session, made)
  return made
}

export function useCropDrag(session: EngineSession) {
  const { read, subscribe } = cropChannel(session)
  return useSyncExternalStore(subscribe, read, read)
}


const compactHosts = new WeakMap<EngineSession, HTMLDivElement>()
export function setCompactCropHost(session: EngineSession, element: HTMLDivElement | null) {
  if (element) compactHosts.set(session, element)
  else compactHosts.delete(session)
}
export function compactCropHost(session: EngineSession) {
  return compactHosts.get(session)
}
