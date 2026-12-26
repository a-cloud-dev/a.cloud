import type { Signal } from '../theme/signal'

export const WIDTH = 168
export const HEIGHT = 44
export const GRID = 8
export const STEP = 16
export const LEAP = 64

export type Place = { x: number; y: number }

export type GraphNode = { id: string; label: string; signal?: Signal; x?: number; y?: number }

export type GraphEdge = { source: string; target: string; label?: string }

export type View = { x: number; y: number; k: number }

export type GraphProps = {
  label: string
  nodes: readonly GraphNode[]
  edges: readonly GraphEdge[]
  empty?: string
  onMove?: (id: string, place: Place) => void
  onConnect?: (from: string, to: string) => void
  onDisconnect?: (from: string, to: string) => void
  onOpen?: (id: string) => void
  onAdd?: (place: Place) => void
}

export type Draft = Place & { id: string }

export type Linking = { from: string; to: string; at?: Place }

export type Picked = { key: string; source: string; target: string; anchor: string }

export const snap = (value: number): number => Math.round(value / GRID) * GRID
