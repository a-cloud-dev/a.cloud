import { router, usePoll } from '@inertiajs/react'
import type { LeavingView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { ProgressBar } from '@/ui/ProgressBar'
import { tellErrors } from './users/suspension'

const POLL_MS = 2000

const WHAT = {
  account: { shownIn: 'deleted', path: '/admin/users' },
  folder: { shownIn: 'folders', path: '/admin/team-folders' },
} as const

const stageOf = ({ done, all }: LeavingView) => (done === 0 ? 'versions' : done < all ? 'progress' : 'traces')

type Props = { leaving: LeavingView; kind: keyof typeof WHAT; id: number; name: string }

export function LeavingProgress({ leaving, kind, id, name }: Props) {
  const t = useT()
  const format = useFormat()
  const { shownIn, path } = WHAT[kind]
  usePoll(POLL_MS, { only: [shownIn] })
  const isCounting = leaving.done > 0 && leaving.done < leaving.all
  const again = () => router.delete(`${path}/${id}/purge`, { preserveScroll: true, preserveState: true, onError: tellErrors(t) })
  return (
    <div className="grid justify-items-start gap-1">
      <ProgressBar className="max-w-60" tone={leaving.isStuck ? 'error' : 'primary'} value={isCounting || leaving.isStuck ? leaving.done / leaving.all : undefined} label={t('admin.leaving.of', { name })} />
      <p role="status" className="text-sm text-muted-foreground">
        {leaving.isStuck
          ? t(`admin.leaving.stuck.${kind}`, { time: format.modified(leaving.nextAt) })
          : t(`admin.leaving.${stageOf(leaving)}`, { done: format.number(leaving.done), all: format.number(leaving.all) })}
      </p>
      {leaving.isStuck ? (
        <Button variant="outlined" onClick={again}>
          {t('admin.leaving.again')}
        </Button>
      ) : null}
    </div>
  )
}
