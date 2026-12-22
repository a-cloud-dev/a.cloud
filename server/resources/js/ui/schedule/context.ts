import { createContext, useContext } from 'react'
import type { Formatter } from './format'
import type { ScheduleLabels } from './types'

export type ScheduleText = { fmt: Formatter; labels: ScheduleLabels; zone: string }

export const ScheduleTextContext = createContext<ScheduleText | null>(null)

export function useScheduleText(): ScheduleText {
  const text = useContext(ScheduleTextContext)
  if (!text) throw new Error('ScheduleTextContext is missing')
  return text
}
