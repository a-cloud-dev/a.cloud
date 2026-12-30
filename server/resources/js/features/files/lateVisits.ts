import { late } from '@/ui/dom/late'
import type * as Visits from './fileVisits'

const load = () => import('./fileVisits')

export const starEntries = (...given: Parameters<typeof Visits.starEntries>): void => late(load, (visits) => visits.starEntries(...given))
export const restoreEntries = (...given: Parameters<typeof Visits.restoreEntries>): void => late(load, (visits) => visits.restoreEntries(...given))
export const trashEntries = (...given: Parameters<typeof Visits.trashEntries>): void => late(load, (visits) => visits.trashEntries(...given))
export const moveEntries = (...given: Parameters<typeof Visits.moveEntries>): void => late(load, (visits) => visits.moveEntries(...given))
export const copyEntries = (...given: Parameters<typeof Visits.copyEntries>): void => late(load, (visits) => visits.copyEntries(...given))
