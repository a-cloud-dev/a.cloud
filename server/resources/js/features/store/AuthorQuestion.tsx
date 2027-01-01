import { router } from '@inertiajs/react'
import { useState } from 'react'
import type { AppAuthorQuestionView, AppAuthorRequest } from '@/types/api'
import { useT, type MessageKey } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { CopyButton } from '@/ui/CopyButton'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { Disclosure } from '@/ui/Disclosure'
import { notifyError } from '@/ui/dom/snackbar'
import { Properties, Property } from '@/ui/kit/Properties'

type Props = { id: string; name: string; question: AppAuthorQuestionView | null }

const SHOWN_OF_A_KEY = 16

const shortKey = (key: string): string => key.slice(0, SHOWN_OF_A_KEY).replace(/.{4}(?=.)/g, '$& ')

function KeyRow({ label, copy, value }: { label: MessageKey; copy: MessageKey; value: string }) {
  const t = useT()
  return (
    <Property label={t(label)} after={<CopyButton small value={value} label={t(copy)} />}>
      <span className="font-mono text-xs whitespace-nowrap">{shortKey(value)}</span>
    </Property>
  )
}

export function AuthorQuestion({ id, name, question }: Props) {
  const t = useT()
  const [isAsking, setAsking] = useState(false)
  if (question === null) return null
  const { source, oldKey, newKey, isDeclined } = question
  const answer = (accepts: boolean) => {
    setAsking(false)
    const given: AppAuthorRequest = { oldKey, newKey, accepts }
    router.post(`/admin/apps/${encodeURIComponent(id)}/author`, given, { preserveScroll: true, onError: () => notifyError(t('store.author.changed')) })
  }
  return (
    <>
      <Callout tone={isDeclined ? 'info' : 'warning'} title={t(isDeclined ? 'store.author.keptTitle' : 'store.author.title', { name })}>
        <p className="m-0">{t(isDeclined ? 'store.author.kept' : 'store.author.body', { source })}</p>
        {isDeclined ? null : <p className="m-0">{t('store.author.until')}</p>}
        <Disclosure title={t('store.author.details')}>
          <p className="m-0">{t('store.author.compare')}</p>
          <Properties fits>
            <KeyRow label="store.author.old" copy="store.author.copyOld" value={oldKey} />
            <KeyRow label="store.author.new" copy="store.author.copyNew" value={newKey} />
          </Properties>
        </Disclosure>
        <div className="flex flex-wrap gap-2">
          {isDeclined ? null : (
            <Button variant="outlined" onClick={() => answer(false)}>
              {t('store.author.keep')}
            </Button>
          )}
          <Button variant="outlined" onClick={() => setAsking(true)}>
            {t('store.author.accept')}
          </Button>
        </div>
      </Callout>
      {isAsking ? <ConfirmDialog title={t('store.author.ask', { name })} description={t('store.author.askBody')} confirmLabel={t('store.author.confirm')} onConfirm={() => answer(true)} onCancel={() => setAsking(false)} /> : null}
    </>
  )
}
