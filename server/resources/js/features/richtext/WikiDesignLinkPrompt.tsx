import { useState } from 'react'
import { usePage } from '@inertiajs/react'
import { LinkIcon } from 'lucide-react'
import type { DocsEngine } from '@/features/office'
import { call } from '@/http/client'
import { urls } from '@/http/url'
import { useT } from '@/i18n'
import type { FileEntry } from '@/types/api'
import { Button } from '@/ui/Button'
import { Frame } from '@/ui/Box'
import { useAbortableRequest } from '@/ui/hooks/useAbortableRequest'
import { insertLinkParagraph } from './blocks'

export function wikiDesignSource(url: string): number | null {
  if (!/^\/wiki\/pages\/[1-9]\d*\/edit(?:\?|$)/.test(url)) return null
  const values = new URL(url, 'https://acloud.invalid').searchParams.getAll('designLink')
  if (values.length !== 1 || !/^[1-9]\d*$/.test(values[0] ?? '')) return null
  const id = Number(values[0])
  return Number.isSafeInteger(id) ? id : null
}

type Status = 'ready' | 'checking' | 'inserted' | 'failed'

function DesignDraftAction({ engine, fileId }: { engine: DocsEngine; fileId: number }) {
  const t = useT()
  const [status, setStatus] = useState<Status>('ready')
  const request = useAbortableRequest()
  const insert = async () => {
    if (status === 'inserted') return
    const controller = request.begin()
    if (!controller) return
    setStatus('checking')
    try {
      const entry = await call<FileEntry>('get', `/files/${fileId}`, undefined, controller.signal)
      if (controller.signal.aborted) return
      if (entry.id !== fileId || entry.isDir || entry.trashedAt !== null || !entry.name.toLowerCase().endsWith('.figcraft')) {
        setStatus('failed')
        return
      }
      const accepted = engine.exec(insertLinkParagraph(urls.designEditor(fileId), t('connect.design.linkLabel')))
      setStatus(accepted ? 'inserted' : 'failed')
    } catch {
      if (!controller.signal.aborted) setStatus('failed')
    } finally {
      request.finish(controller)
    }
  }

  return (
    <Frame className="mb-3 flex flex-wrap items-center justify-between gap-2 px-3 py-2">
      <p role={status === 'failed' ? 'alert' : 'status'} className="text-sm text-muted-foreground">
        {t(status === 'inserted' ? 'connect.design.wiki.inserted' : status === 'failed' ? 'connect.design.wiki.unavailable' : 'connect.design.wiki.pending')}
      </p>
      {status !== 'inserted' ? (
        <Button compact variant="outlined" icon={LinkIcon} disabled={status === 'checking'} onClick={() => void insert()}>
          {t('connect.design.wiki.insert')}
        </Button>
      ) : null}
    </Frame>
  )
}

export function WikiDesignLinkPrompt({ engine }: { engine: DocsEngine }) {
  const source = wikiDesignSource(usePage().url)
  return source === null ? null : <DesignDraftAction key={source} engine={engine} fileId={source} />
}
