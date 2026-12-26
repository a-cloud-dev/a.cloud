import { createStore } from '@/store'

export const newFolder = createStore<{ parentId: number } | null>(null)
