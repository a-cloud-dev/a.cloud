import { loadTexts } from './index'

const EVERY_PART = ['account', 'administration', 'details', 'home', 'assistant', 'drawings', 'finding', 'managers', 'results', 'engine', 'health', 'permissions', 'richtext', 'store', 'trail', 'trouble'] as const

await Promise.all([loadTexts(EVERY_PART, 'en'), loadTexts(EVERY_PART, 'de')])
