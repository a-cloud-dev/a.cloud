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

type Props = { leaving: LeavingView; kind: keyof typeof WHAT; id: number; name: string }

const stageOf = ({ done, all }: LeavingView) => (done === 0 ? 'versions' : done < all ? 'progress' : 'traces')

function useWords({ leaving, kind }: Pick<Props, 'leaving' | 'kind'>): string {
  const t = useT()
  const format = useFormat()
  const { receiver } = leaving
  const time = format.modified(leaving.nextAt)
  const counted = { done: format.number(leaving.done), all: format.number(leaving.all) }
  if (!receiver) return leaving.isStuck ? t(`admin.leaving.stuck.${kind}`, { time }) : t(`admin.leaving.${stageOf(leaving)}`, counted)
  if (receiver.isGone) return t('admin.handing.gone')
  const said = { ...counted, time, receiver: receiver.name ?? t('admin.handing.nobody') }
  if (leaving.hasAWayOut) return t('admin.handing.failing', said)
  if (leaving.isStuck) return t('admin.handing.stuck', said)
  return leaving.done < leaving.all ? t('admin.handing.progress', said) : t('admin.handing.traces', said)
}

export function LeavingProgress({ leaving, kind, id, name }: Props) {
  const t = useT()
  const { shownIn, path } = WHAT[kind]
  const words = useWords({ leaving, kind })
  usePoll(POLL_MS, { only: [shownIn] })
  const { receiver } = leaving
  const hasStopped = leaving.isStuck || leaving.hasAWayOut
  const isCounting = leaving.done < leaving.all && (leaving.done > 0 || receiver !== null)
  const keep = { preserveScroll: true, preserveState: true, onError: tellErrors(t) }
  const again = () => (receiver ? router.delete(`${path}/${id}`, { ...keep, data: { mode: receiver.mode, targetId: receiver.id } }) : router.delete(`${path}/${id}/purge`, keep))
  return (
    <div className="grid justify-items-start gap-1">
      <ProgressBar className="max-w-60" tone={hasStopped ? 'error' : 'primary'} value={isCounting || hasStopped ? leaving.done / leaving.all : undefined} label={t('admin.leaving.of', { name })} />
      <p role="status" className="text-sm text-muted-foreground">
        {words}
      </p>
      {leaving.isStuck && !receiver?.isGone ? (
        <Button variant="outlined" onClick={again}>
          {t('admin.leaving.again')}
        </Button>
      ) : null}
    </div>
  )
}
