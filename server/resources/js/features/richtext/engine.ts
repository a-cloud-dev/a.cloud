import { translate } from '@/i18n'
import { createRichEngine as createEngine, type RichEngine, type RichOptions } from '@/ui/RichText'

export type ChildLink = { id: number; title: string; emoji: string }

type Context = { tocTitle: string; childrenTitle: string; children: () => readonly ChildLink[] }

export function createRichEngine({ context, ...options }: Omit<RichOptions, 'context' | 'compact' | 'media' | 'plugins'> & { context: Context }): RichEngine | null {
  const children = () => context.children().map(({ id, title, emoji }) => ({ href: `/wiki/pages/${id}`, title, emoji }))
  return createEngine({ ...options, context: { ...context, children, plainCode: translate(options.lang === 'de' ? 'de' : 'en', 'rt.code.plain') } })
}
