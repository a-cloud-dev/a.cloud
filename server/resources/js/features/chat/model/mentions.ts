import type { ChatMember } from '@/types/api'
import { linkParts } from '@/features/meet/light'

export type BodyPart = { text: string; href: string | null; mention: boolean }

function escaped(name: string): string {
  return name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
}

function mentionPattern(names: readonly string[]): RegExp | null {
  const sorted = names.filter((name) => name !== '').sort((a, b) => b.length - a.length)
  if (sorted.length === 0) return null
  return new RegExp(`(^|\\s)@(${sorted.map(escaped).join('|')})(?![\\p{L}\\p{N}_])`, 'gu')
}

export function mentionedIds(text: string, members: readonly ChatMember[]): string[] {
  const found = new Set<string>()
  for (const member of members) {
    const pattern = mentionPattern([member.name, member.username])
    if (pattern && pattern.test(text)) found.add(member.userId)
  }
  return [...found]
}

function mentionSplit(body: string, names: readonly string[]): BodyPart[] {
  const pattern = mentionPattern(names)
  if (!pattern) return [{ text: body, href: null, mention: false }]
  const parts: BodyPart[] = []
  let last = 0
  for (const match of body.matchAll(pattern)) {
    const lead = match[1] ?? ''
    const start = match.index + lead.length
    if (start > last) parts.push({ text: body.slice(last, start), href: null, mention: false })
    parts.push({ text: `@${match[2] ?? ''}`, href: null, mention: true })
    last = start + 1 + (match[2]?.length ?? 0)
  }
  if (last < body.length) parts.push({ text: body.slice(last), href: null, mention: false })
  return parts
}

export function bodyParts(body: string, names: readonly string[]): BodyPart[] {
  return mentionSplit(body, names).flatMap((part) => (part.mention ? [part] : linkParts(part.text).map((link) => ({ ...link, mention: false }))))
}
