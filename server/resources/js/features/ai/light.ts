import { lazy } from 'react'

export const AiPanel = lazy(() => import('./AiPanel').then((m) => ({ default: m.AiPanel })))
export { faultWords } from './told'
