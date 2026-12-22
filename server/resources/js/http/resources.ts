import type { DeletionPlanView, FileVersion } from '@/types/api'
import { httpApi } from './client'
import { ResourceCache } from './resource'

export const versionsCache = new ResourceCache<FileVersion[]>()
export const deletionCache = new ResourceCache<DeletionPlanView>()

export const loaders = {
  versions: (id: number) => () => httpApi.versions(id),
  deletion: (id: number) => () => httpApi.deletionPlan(id),
}
