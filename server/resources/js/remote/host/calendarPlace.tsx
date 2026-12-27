import { use } from 'react'
import { Filled } from './named.ts'

export const useCalendarHeight = () => (use(Filled) ? 'min-h-0 flex-1' : 'h-[max(24rem,calc(100dvh-14rem))]')

export function CalendarPlace() {
  const height = useCalendarHeight()
  return <div data-slot="calendar-place" className={height} />
}
