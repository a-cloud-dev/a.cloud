import { useReducer, useRef } from 'react'
import { ArrowLeftIcon, SaveIcon } from 'lucide-react'
import type { FileEntry, PluginEditorPageView } from '@/types/api'
import { fetchText } from '@/http/client'
import { urls, withQuery } from '@/http/url'
import { putBinary } from '@/http/xsrf'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { StatusChip } from '@/ui/kit'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { usePluginEditorBridge } from '@/ui/hooks/usePluginEditorBridge'

type State = {
  revision: string
  dirty: boolean
  saving: boolean
  loaded: boolean
}

function merge(state: State, patch: Partial<State>): State {
  return { ...state, ...patch }
}

export function PluginEditorPage({ view }: { view: PluginEditorPageView }) {
  const t = useT()
  const iframeRef = useRef<HTMLIFrameElement>(null)
  const [state, patch] = useReducer(merge, {
    revision: view.revision,
    dirty: false,
    saving: false,
    loaded: false,
  })

  const backHref = view.parentId ? urls.folder(view.parentId) : '/files'
  const assetSrc = `/plugin-assets/${encodeURIComponent(view.editor.pluginId)}/${encodeURIComponent(view.editor.pluginVersion)}/${view.editor.entry.replace(/^\/+/, '')}`

  const bridge = usePluginEditorBridge(iframeRef, {
    onReady: () => {
      void fetchText(`/files/${view.file.id}/content`)
        .then((text) => {
          bridge.sendInit({
            name: view.file.name,
            mime: view.file.mime,
            text,
            canEdit: view.canEdit,
          })
          patch({ loaded: true })
        })
        .catch(() => {
          notifyError(t('admin.store.editor.loadFailed'))
        })
    },
    onDirty: (dirty) => patch({ dirty }),
    onSave: (text) => {
      if (!view.canEdit || state.saving) return
      patch({ saving: true })
      const url = withQuery(`/files/${view.file.id}/plugin-bytes`, { revision: state.revision })
      void putBinary<FileEntry>(url, text, view.file.mime || 'text/plain; charset=utf-8')
        .then((updated) => {
          patch({ saving: false, dirty: false, revision: updated.etag })
          bridge.notifySaved(updated.etag)
          notify(t('admin.store.editor.saved'))
        })
        .catch(() => {
          patch({ saving: false })
          notifyError(t('admin.store.editor.saveFailed'))
        })
    },
  })

  return (
    <div className="flex h-full min-h-0 flex-col bg-background">
      <header className="flex h-12 shrink-0 items-center justify-between gap-3 border-b border-border px-3">
        <div className="flex min-w-0 items-center gap-2">
          <Button variant="text" compact icon={ArrowLeftIcon} href={backHref}>
            {t('admin.store.editor.back')}
          </Button>
          {view.editor.iconUrl ? (
            <img src={view.editor.iconUrl} alt="" width={20} height={20} className="size-5 shrink-0 object-contain" />
          ) : null}
          <span className="truncate text-sm font-medium text-foreground">{view.file.name}</span>
          <StatusChip tone="neutral" label={view.editor.title} />
        </div>

        <div className="flex items-center gap-2">
          {view.canEdit ? (
            <>
              <StatusChip
                tone={state.dirty ? 'warning' : 'success'}
                label={state.dirty ? t('admin.store.editor.unsaved') : t('admin.store.editor.saved')}
              />
              <Button
                variant="filled"
                compact
                icon={SaveIcon}
                disabled={!state.loaded || state.saving || !state.dirty}
                onClick={() => bridge.requestSave()}
              >
                {t('admin.store.editor.save')}
              </Button>
            </>
          ) : (
            <StatusChip tone="neutral" label={t('admin.store.editor.readOnly')} />
          )}
        </div>
      </header>

      <iframe
        ref={iframeRef}
        src={assetSrc}
        title={`${view.file.name} — ${view.editor.title}`}
        sandbox="allow-scripts"
        className="min-h-0 w-full flex-1 border-0 bg-background"
      />
    </div>
  )
}
