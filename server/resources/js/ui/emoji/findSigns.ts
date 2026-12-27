import type { Locale } from '@/i18n'
import { SIGNS, type Sign } from './signs'

const plain = (text: string) => text.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '')

const nameOf = (one: Sign, locale: Locale) => one[locale].split(', ')[0] ?? one.sign

const rows = SIGNS.map((one) => ({ one, words: [...one.codes, ...plain(`${one.en}, ${one.de}`).split(/[\s,]+/)] }))

export function findSigns(typed: string, locale: Locale): { sign: string; name: string }[] {
  const wanted = plain(typed).trim().replace(/^:|:$/g, '').split(/\s+/).filter(Boolean)
  const starting = rows.filter(({ words }) => wanted.every((part) => words.some((word) => word.startsWith(part))))
  const holding = rows.filter((row) => !starting.includes(row) && wanted.every((part) => row.words.some((word) => word.includes(part))))
  return [...starting, ...holding].map(({ one }) => ({ sign: one.sign, name: nameOf(one, locale) }))
}
