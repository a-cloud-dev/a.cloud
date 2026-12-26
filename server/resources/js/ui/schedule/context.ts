import { createContext, useContext } from 'react'
import type { Formatter } from './format'

export type ScheduleText = { fmt: Formatter; zone: string }

export const ScheduleTextContext = createContext<ScheduleText | null>(null)

export function useScheduleText(): ScheduleText {
  const text = useContext(ScheduleTextContext)
  if (!text) throw new Error('ScheduleTextContext is missing')
  return text
}
