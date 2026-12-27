import { lazy } from 'react'
import { ensureTemporal } from '@/ui/schedule/temporal'

export const RemoteChart = lazy(() => import('./chart.tsx'))
export const RemoteTimeline = lazy(() => import('./timeline.tsx'))
export const RemoteGraph = lazy(() => import('./graph.tsx'))
export const RemoteMonthPicker = lazy(() => import('./monthPicker.tsx'))
export const RemoteCalendar = lazy(() => Promise.all([import('./calendar.tsx'), ensureTemporal()]).then(([module]) => module))
