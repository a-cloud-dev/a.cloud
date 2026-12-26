import { useSyncExternalStore } from 'react'
import { useT } from '@/i18n'
import type { RichTextSession } from '../document/session'

export function Fullness({ session }: { session: RichTextSession }) {
  const t = useT()
  const excess = useSyncExternalStore(session.watch, session.excess, session.excess)
  const text = excess === null ? '' : excess === 0 ? t('rt.nearlyFull') : t('rt.tooLong', { n: excess })
  return (
    <p role="status" className="px-2 text-sm text-muted-foreground not-empty:py-1 data-[over]:text-destructive" data-over={excess ? '' : undefined}>
      {text}
    </p>
  )
}
