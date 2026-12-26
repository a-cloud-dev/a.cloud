import { createStore, useStore } from '@/store'

type Overlay = 'palette' | 'help' | 'notifications' | null

const overlay = createStore<Overlay>(null)

export const openOverlay = overlay.set

export const useOverlay = (): Overlay => useStore(overlay)
