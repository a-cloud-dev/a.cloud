import { useSyncExternalStore } from 'react'
import { documentLanguage } from '../../hooks/documentLanguage'
import type { RichTextSession } from '../document/session'
import type { RichTextLabels } from '../labels'

export function Fullness({ session, labels }: { session: RichTextSession; labels: RichTextLabels }) {
  const excess = useSyncExternalStore(session.watch, session.excess, session.excess)
  const text = excess === null ? '' : excess === 0 ? labels.nearlyFull : labels.tooLong.replace('{n}', excess.toLocaleString(documentLanguage()))
  return (
    <p role="status" className="px-2 text-sm text-muted-foreground not-empty:py-1 data-[over]:text-destructive" data-over={excess ? '' : undefined}>
      {text}
    </p>
  )
}
