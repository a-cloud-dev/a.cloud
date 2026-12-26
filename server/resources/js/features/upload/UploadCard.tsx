import { useState } from 'react'
import { useFormat, useT } from '@/i18n'
import { Frame } from '@/ui/Box'
import { Button, IconButton } from '@/ui/Button'
import { Icon } from '@/ui/Icon'
import { FileTypeIcon } from '@/ui/FileTypeIcon'
import { ProgressBar } from '@/ui/ProgressBar'
import type { UploadItem } from './queueState'
import { uploads, useUploads } from './uploads'
import { ChevronDownIcon, ChevronUpIcon, CircleCheckIcon, RefreshCwIcon, XIcon } from 'lucide-react'

function Row({ item }: { item: UploadItem }) {
  const t = useT()
  const format = useFormat()
  const fraction = item.size > 0 ? item.loaded / item.size : item.status === 'done' ? 1 : 0
  const running = item.status === 'uploading' || item.status === 'queued'
  return (
    <li className="flex items-start gap-3 border-b border-border px-3 py-2 last:border-b-0">
      <span className="pt-0.5">
        <FileTypeIcon mime={item.mime} name={item.name} isDir={false} size={20} />
      </span>
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm" title={item.name}>
          {item.name}
        </p>
        {running ? (
          <>
            <p className="text-xs text-muted-foreground">{item.status === 'queued' ? t('upload.waiting') : `${format.bytes(item.loaded)} / ${format.bytes(item.size)}`}</p>
            <ProgressBar className="mt-1" value={fraction} label={t('upload.progressOf', { name: item.name })} />
          </>
        ) : null}
        {item.status === 'conflict' ? (
          <>
            <p className="text-xs text-muted-foreground">{t('upload.conflict')}</p>
            <div className="mt-1 flex gap-2">
              <Button compact onClick={() => uploads.resolveConflict(item.id, 'rename')}>
                {t('upload.keepBoth')}
              </Button>
              <Button compact onClick={() => uploads.resolveConflict(item.id, 'replace')}>
                {t('upload.replace')}
              </Button>
            </div>
          </>
        ) : null}
        {item.status === 'error' ? <p className="text-xs text-destructive">{typeof item.errorMessage === 'object' && item.errorMessage ? t(item.errorMessage.key) : (item.errorMessage ?? t('upload.failed'))}</p> : null}
        {item.status === 'cancelled' ? <p className="text-xs text-muted-foreground">{t('upload.cancelled')}</p> : null}
      </div>
      <div className="flex h-6 items-center">
        {item.status === 'done' ? <Icon icon={CircleCheckIcon} size={20} className="text-signal-green" /> : null}
        {item.status === 'error' || item.status === 'cancelled' ? <IconButton small icon={RefreshCwIcon} label={t('upload.retry')} onClick={() => uploads.retry(item.id)} /> : null}
        {running || item.status === 'conflict' ? <IconButton small icon={XIcon} label={t('upload.cancel')} onClick={() => uploads.cancel(item.id)} /> : null}
      </div>
    </li>
  )
}

export function UploadCard() {
  const t = useT()
  const items = useUploads()
  const [collapsed, setCollapsed] = useState(false)
  const active = items.filter((item) => item.status === 'queued' || item.status === 'uploading').length
  const waiting = items.filter((item) => item.status === 'conflict').length
  const failed = items.filter((item) => item.status === 'error').length
  const finished = items.every((item) => item.status !== 'queued' && item.status !== 'uploading' && item.status !== 'conflict')
  const title =
    active > 0
      ? t.plural('upload.uploading', active)
      : waiting > 0
        ? t.plural('upload.needsAnswer', waiting)
        : failed > 0
          ? t.plural('upload.someFailed', failed)
          : t.plural('upload.complete', items.filter((item) => item.status === 'done').length)
  if (items.length === 0) return null
  return (
    <Frame tone="elevated" role="region" aria-label={t('upload.region')} className="fixed right-2 bottom-20 left-2 z-1400 overflow-hidden text-popover-foreground shadow-lg sm:right-6 sm:bottom-0 sm:left-auto sm:w-90 sm:rounded-b-none">
      <div className="flex h-11 items-center gap-1 border-b border-border pr-2 pl-3">
        <h2 role="status" aria-live="polite" className="flex-1 text-sm font-semibold">
          {title}
        </h2>
        {active + waiting > 0 ? (
          <Button compact onClick={() => uploads.cancelAll()}>
            {t('upload.cancelAll')}
          </Button>
        ) : null}
        <IconButton icon={collapsed ? ChevronUpIcon : ChevronDownIcon} label={collapsed ? t('upload.expand') : t('upload.collapse')} aria-expanded={!collapsed} onClick={() => setCollapsed(!collapsed)} tip={false} />
        {finished ? <IconButton icon={XIcon} label={t('common.close')} onClick={() => uploads.clearFinished()} tip={false} /> : null}
      </div>
      {collapsed ? null : (
        <ul className="p-0 scroll-thin max-h-66 overflow-y-auto">
          {items.map((item) => (
            <Row key={item.id} item={item} />
          ))}
        </ul>
      )}
    </Frame>
  )
}
