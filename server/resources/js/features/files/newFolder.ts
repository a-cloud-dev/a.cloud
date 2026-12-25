import { createStore } from '@/ui/store'

export const newFolder = createStore<{ parentId: number } | null>(null)
