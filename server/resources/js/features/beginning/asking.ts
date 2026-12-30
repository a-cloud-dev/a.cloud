import type { BeginValues } from '@a-cloud/ui/begin'
import type { Begins } from '@/types/api'
import { createStore } from '@/store'
import type { Giving } from './launch'
import type { Offered } from './offers'

type Asked = { offered: readonly Offered[]; given: BeginValues; giving: Giving }

export const begins = createStore<Begins | undefined>(undefined)
export const asked = createStore<Asked | null>(null)
