import { router } from '@inertiajs/react'
import { useState } from 'react'
import type { AppAuthorQuestionView, AppAuthorRequest } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { ConfirmDialog } from '@/ui/ConfirmDialog'

type Props = { id: string; name: string; question: AppAuthorQuestionView | null }

export function AuthorQuestion({ id, name, question }: Props) {
  const t = useT()
  const [isAsking, setAsking] = useState(false)
  if (question === null) return null
  const { source, key, isDeclined } = question
  const answer = (accepts: boolean) => {
    setAsking(false)
    const given: AppAuthorRequest = { key, accepts }
    router.post(`/admin/apps/${encodeURIComponent(id)}/author`, given, { preserveScroll: true })
  }
  return (
    <>
      <Callout tone={isDeclined ? 'info' : 'warning'} title={t(isDeclined ? 'store.author.keptTitle' : 'store.author.title', { name })}>
        <p className="m-0">{t(isDeclined ? 'store.author.kept' : 'store.author.body', { source })}</p>
        {isDeclined ? null : <p className="m-0">{t('store.author.until')}</p>}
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
