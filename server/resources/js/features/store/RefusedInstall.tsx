import { useState } from 'react'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { managedSentence } from './managed'
import type { Refusal } from './refusal'

export function RefusedInstall({ name, refusal }: { name: string; refusal: Refusal }) {
  const t = useT()
  const format = useFormat()
  const sentence = managedSentence(t, format, refusal.managed ?? {})
  const [open, setOpen] = useState(false)
  if (sentence !== null) return <Callout tone="danger">{sentence}</Callout>
  return (
    <div className="mb-3 flex min-w-0 flex-col items-start gap-1">
      <Callout tone="danger">{t(refusal.message, { name })}</Callout>
      <Button variant="text" aria-expanded={open} onClick={() => setOpen(!open)}>
        {t(open ? 'store.refused.hide' : 'store.refused.show')}
      </Button>
      {open ? <pre className="max-h-40 w-full overflow-auto rounded-md bg-muted p-3 text-xs whitespace-pre-wrap break-words">{refusal.details}</pre> : null}
    </div>
  )
}
