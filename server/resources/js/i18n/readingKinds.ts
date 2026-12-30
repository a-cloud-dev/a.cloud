import type { useT } from '@/i18n'

type Translate = ReturnType<typeof useT>

const NAMED = {
  'application/pdf': 'reading.kind.pdf',
  'image/*': 'reading.kind.image',
  'video/*': 'reading.kind.video',
  'audio/*': 'reading.kind.audio',
} as const

const isNamed = (kind: string): kind is keyof typeof NAMED => Object.hasOwn(NAMED, kind)

export const kindWords = (t: Translate, kinds: readonly string[]): string =>
  kinds.map((kind) => (isNamed(kind) ? t(NAMED[kind]) : t('reading.kind.type', { type: kind }))).join(', ')
