import { loadTexts } from './index'

const EVERY_PART = ['account', 'administration', 'managers', 'store', 'trouble'] as const

await Promise.all([loadTexts(EVERY_PART, 'en'), loadTexts(EVERY_PART, 'de')])
