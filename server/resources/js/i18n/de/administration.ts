import type { en as english } from '../en/administration'
import { deAdmin } from './admin'
import { deAdminEngine } from './adminEngine'
import { deAdminPlatform } from './adminPlatform'

export const de: Record<keyof typeof english, string> = { ...deAdmin, ...deAdminEngine, ...deAdminPlatform }
