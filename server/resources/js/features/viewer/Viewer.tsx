import { Suspense, lazy, type KeyboardEvent } from 'react'
import { useT, useFormat } from '@/i18n'
import { loadText } from '@/http/text'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { FileTypeIcon } from '@/ui/FileTypeIcon'
import { Button, IconButton, IconLink } from '@/ui/Button'
import { FullscreenDialog } from '@/ui/FullscreenDialog'
import { stepTo, targetFor, viewerKind, type ViewerItem } from './viewerState'
import { ArrowLeftIcon, ChevronLeftIcon, ChevronRightIcon, DownloadIcon, UserPlusIcon } from 'lucide-react'
import { FILES } from '@/ui/dom/crossing'

const Markdown = lazy(() => import('@/ui/Markdown').then((m) => ({ default: m.Markdown })))

export type ViewerProps = {
  items: readonly ViewerItem[]
  openId: number
  contentUrl: (id: number) => string
  downloadUrl: (id: number) => string
  onNavigate: (id: number) => void
  onClose: () => void
  onShare?: (id: number) => void
}

type Loaded = { text: string } | { failed: true } | null

function attempt(url: string, signal: AbortSignal): Promise<Loaded> {
  return loadText(url, signal).then(
    (text) => ({ text }),
    () => ({ failed: true }),
  )
}

function TextBody({ url, markdown }: { url: string; markdown: boolean }) {
  const t = useT()
  const loaded = useAsyncResult<Loaded>(url, attempt, null, 0)
  if (loaded && 'failed' in loaded) return <p role="alert">{t('viewer.loadFailed')}</p>
  if (markdown && loaded) {
    return (
      <article className="scroll-thin max-h-full w-full max-w-220 overflow-auto rounded-md bg-background p-6 text-base text-foreground wrap-anywhere">
        <Suspense fallback={<p>{t('common.loading')}</p>}>
          <Markdown text={loaded.text} from={FILES} />
        </Suspense>
      </article>
    )
  }
  return (
    <pre className="scroll-thin max-h-full w-full max-w-220 overflow-auto rounded-md bg-background p-6 font-mono text-sm leading-relaxed wrap-anywhere whitespace-pre-wrap text-foreground">
      {loaded ? loaded.text : t('common.loading')}
    </pre>
  )
}

function Stage({ item, url, downloadUrl }: { item: ViewerItem; url: string; downloadUrl: string }) {
  const t = useT()
  const format = useFormat()
  switch (viewerKind(item)) {
    case 'image':
      return <img key={item.id} className="max-h-full max-w-full rounded-sm object-contain" src={url} alt={item.name} />
    case 'pdf':
      return <iframe key={item.id} className="h-full w-full max-w-240 rounded-sm border-0 bg-white" src={url} title={item.name} />
    case 'video':
      return <video key={item.id} className="max-h-full max-w-full rounded-sm object-contain" src={url} controls autoPlay aria-label={item.name} />
    case 'audio':
      return (
        <div className="flex flex-col items-center gap-4">
          <FileTypeIcon mime={item.mime} name={item.name} isDir={false} size={96} />
          <audio key={item.id} src={url} controls aria-label={item.name} />
        </div>
      )
    case 'markdown':
      return <TextBody url={url} markdown />
    case 'text':
      return <TextBody url={url} markdown={false} />
    case 'none':
      return (
        <div className="flex flex-col items-center gap-4">
          <FileTypeIcon mime={item.mime} name={item.name} isDir={false} size={96} />
          <p>{t('viewer.noPreview')}</p>
          <p className="text-sm text-muted-foreground">{format.bytes(item.size)}</p>
          <Button variant="filled" icon={DownloadIcon} href={downloadUrl} download>
            {t('files.action.download')}
          </Button>
        </div>
      )
  }
}

export default function Viewer({ items, openId, contentUrl, downloadUrl, onNavigate, onClose, onShare }: ViewerProps) {
  const t = useT()
  const index = items.findIndex((item) => item.id === openId)
  const item = items[index]
  const previous = stepTo(items, openId, -1)
  const next = stepTo(items, openId, 1)
  const onKeyDown = (event: KeyboardEvent) => {
    const target = targetFor(items, openId, event.key)
    if (target !== null) {
      event.preventDefault()
      onNavigate(target)
    }
  }
  if (!item) return null
  return (
    <FullscreenDialog label={item.name} onClose={onClose} onKeyDown={onKeyDown}>
      <header className="dark flex h-14 items-center gap-3 bg-linear-to-b from-black/60 to-transparent px-3 text-foreground">
        <IconButton icon={ArrowLeftIcon} label={t('viewer.close')} onClick={onClose} />
        <FileTypeIcon mime={item.mime} name={item.name} isDir={false} />
        <h2 className="min-w-0 flex-1 truncate text-base font-medium">{item.name}</h2>
        <p aria-live="polite" className="hidden text-sm text-muted-foreground sm:block">
          {t('viewer.position', { index: index + 1, total: items.length })}
        </p>
        {onShare ? <IconButton icon={UserPlusIcon} label={t('files.action.share')} onClick={() => onShare(item.id)} /> : null}
        <IconLink href={downloadUrl(item.id)} icon={DownloadIcon} label={t('files.action.download')} download />
      </header>
      <div className="grid min-h-0 flex-1 place-items-center px-4 pb-4 md:px-12">
        <Stage item={item} url={contentUrl(item.id)} downloadUrl={downloadUrl(item.id)} />
      </div>
      {previous !== null ? (
        <div className="dark absolute top-1/2 left-3 -translate-y-1/2 rounded-full bg-black/50">
          <IconButton icon={ChevronLeftIcon} label={t('viewer.previous')} onClick={() => onNavigate(previous)} />
        </div>
      ) : null}
      {next !== null ? (
        <div className="dark absolute top-1/2 right-3 -translate-y-1/2 rounded-full bg-black/50">
          <IconButton icon={ChevronRightIcon} label={t('viewer.next')} onClick={() => onNavigate(next)} />
        </div>
      ) : null}
    </FullscreenDialog>
  )
}
