import { clamp } from './geometry'

export const HOUR_HEIGHT = 48
const LEAST = 24
const MOST = 120
const STEP = 12

export const nextHourHeight = (height: number, step: 1 | -1): number => clamp(height + step * STEP, LEAST, MOST)
