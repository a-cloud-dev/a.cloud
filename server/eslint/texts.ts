import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { en } from '../resources/js/i18n/messages.ts'

const ROOT = join(import.meta.dirname, '../resources/js')
const THE_TEXTS = /^i18n[/\\](de[/\\]|en[/\\]|index\.ts|messages\.ts)/
const PLURAL = /\.(one|other)$/

function sources(): string[] {
  const names = readdirSync(ROOT, { recursive: true, encoding: 'utf8' })
  return names.filter((name) => /\.tsx?$/.test(name) && !name.includes('.test.') && !THE_TEXTS.test(name)).map((name) => readFileSync(join(ROOT, name), 'utf8'))
}

const escaped = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

function composed(source: string): RegExp[] {
  const found = source.matchAll(/`((?:[\w.-]|\$\{[^{}`]*\})*)`/g)
  const parts = [...found].map(([, text = '']) => text.split(/\$\{[^{}`]*\}/))
  return parts.filter((part) => part.length > 1 && (/^\w+\./.test(part[0] ?? '') || /^\.[a-z]+$/.test(part.at(-1) ?? ''))).map((part) => new RegExp(`^${part.map(escaped).join('[\\w.-]+')}$`))
}

export function unusedTexts(files: string[] = sources(), keys: string[] = Object.keys(en)): string[] {
  const named = new Set(files.flatMap((source) => [...source.matchAll(/['"`]([\w.-]+)['"`]/g)].map(([, name]) => name)))
  const patterns = files.flatMap(composed)
  const isUsed = (key: string) => named.has(key) || patterns.some((pattern) => pattern.test(key))
  return keys.filter((key) => !isUsed(key) && !isUsed(key.replace(PLURAL, '')))
}
