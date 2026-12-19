import { useReducer, useSyncExternalStore } from 'react'
import { router, usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import { ArrowLeftIcon } from 'lucide-react'
import { call } from '@/http/client'
import { Button, IconLink } from '@/ui/Button'
import { Icon } from '@/ui/Icon'
import { triggerDownload } from '@/http/download'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { Skeleton } from '@/ui/Skeleton'
import { EditorHost } from '@/ui/editor/EditorHost'
import type { EngineAssetOverride } from '@/ui/editor/engine/loader'
import { EngineSession } from '@/ui/editor/engine/session'
import type { PluginEditorView } from '@/types/api'
import { useEngineSession } from '@/ui/hooks/useEngineSession'
import { useRunWhen } from '@/ui/hooks/useRunWhen'
import { useSubscription } from '@/ui/hooks/useSubscription'
import { later } from '@/ui/timers'
import { useCollab } from '@/features/collab/light'
import { ShareDialog } from '@/features/share'
import { BarEnd, CompanionRail, InstanceMark, SuiteBarControls, TopBar } from '@/features/shell/light'
import { SaveController } from '../port/SaveController'
import { VersionsDialog } from '../shell/VersionsDialog'
import { returnPath } from './returnPath'
import { EngineHeader, kindMark } from './EngineHeader'
import type { SaveStatus } from '../port/types'
import type { OfficeEditorProps } from '../pageProps'
import type { EditorAdapter } from '@/ui/editor/adapter'
import type { EngineKind } from '@/ui/editor/engine/types'
import { SlideShow } from './adapters/presentation/SlideShow'
import { documentAdapter } from './adapters/document'
import { pdfAdapter } from './adapters/pdf'
import { prepareFor } from './adapters/pdf/prepare'
import { presentationAdapter } from './adapters/presentation'
import { spreadsheetAdapter } from './adapters/spreadsheet'
import { autocorrectPreferred } from './adapters/document/ViewControls'
import { createBytesPort, LinkSlot, type BytesChange } from './bytesPort'
import { loadFonts } from './fonts'
import { useEditorLabels } from './labels'
import { focusOf, marksOf } from './presence'
import { useSharedMode } from './useSharedMode'

type Extra = { controller: SaveController<Uint8Array, BytesChange>; slot: LinkSlot; generation: number }

type Profile = { kind: EngineKind; adapter: EditorAdapter; format: string }

const PROFILES: Readonly<Partial<Record<OfficeEditorProps['kind'], Profile>>> = {
  document: { kind: 'document', adapter: documentAdapter, format: 'docx' },
  spreadsheet: { kind: 'spreadsheet', adapter: spreadsheetAdapter, format: 'xlsx' },
  presentation: { kind: 'presentation', adapter: presentationAdapter, format: 'pptx' },
  pdf: { kind: 'pdf', adapter: pdfAdapter, format: 'pdf' },
}

async function latestRevision(id: number): Promise<string> {
  const entry = await call<{ etag: string }>('get', `/files/${id}`)
  return entry.etag
}

function profileOf(editor: OfficeEditorProps): Profile {
  return PROFILES[editor.kind] ?? { kind: 'document', adapter: documentAdapter, format: 'docx' }
}

function pluginEngineFor(kind: EngineKind, pluginEditors: readonly PluginEditorView[]): EngineAssetOverride | undefined {
  const matched = pluginEditors.find(
    (item) => item.mode === 'engine' && item.id === kind && item.access.state === 'available',
  )
  if (!matched) return undefined
  const entry = matched.entry.replace(/^\/+/, '')
  const dir = entry.includes('/') ? entry.slice(0, entry.lastIndexOf('/') + 1) : ''
  const base = `/plugin-assets/${encodeURIComponent(matched.pluginId)}/${encodeURIComponent(matched.pluginVersion)}`
  return {
    workerUrl: `${base}/${entry}`,
    wasmUrl: `${base}/${dir}acloud_editor_wasm_bg.wasm`,
  }
}

async function start(
  editor: OfficeEditorProps,
  generation: number,
  pluginEditors: readonly PluginEditorView[],
): Promise<{ session: EngineSession; extra: Extra }> {
  const revision = generation > 0 ? await latestRevision(editor.file.id) : editor.revision
  const slot = new LinkSlot()
  const port = createBytesPort(editor.file.id, slot.link)
  const profile = profileOf(editor)
  const engineOverride = pluginEngineFor(profile.kind, pluginEditors)
  const session = await EngineSession.open(
    profile.kind,
    editor.file.name,
    await port.loadModel(),
    editor.kind === 'spreadsheet' || editor.kind === 'pdf' ? [] : await loadFonts(),
    engineOverride,
  )
  if (editor.kind === 'document') session.setAutocorrect(autocorrectPreferred())
  const controller = new SaveController<Uint8Array, BytesChange>({
    port,
    revision,
    checkpointSeconds: editor.limits.checkpointSeconds,
    merge: (_, later) => later,
    scheduler: { later, now: () => Date.now() },
  })
  if (editor.kind === 'pdf') session.prepare = prepareFor(session)
  session.onRun = (_command, _params, outcome) => {
    if (outcome.changed) controller.change({ bytes: () => session.save(profileOf(editor).format) })
  }
  return { session, extra: { controller, slot, generation } }
}

function collabStatus(pending: number, head: number, saved: number): SaveStatus {
  return pending > 0 || head > saved ? { kind: 'dirty' } : { kind: 'saved' }
}

type Dialog = 'share' | 'versions' | null

type Ui = { palette: boolean; dialog: Dialog; waiting: string | null; leaving: boolean; leaveFailed: boolean; presenting: boolean }

function merge(state: Ui, change: Partial<Ui>): Ui {
  return { ...state, ...change }
}

function Ready({ editor, session, extra, generation, onReopen }: { editor: OfficeEditorProps; session: EngineSession; extra: Extra; generation: number; onReopen: () => void }) {
  const { controller, slot } = extra
  const status = useSyncExternalStore(controller.subscribe, controller.getStatus, controller.getStatus)
  const labels = useEditorLabels()
  const me = usePage().props.me
  const userId = me?.id ?? 0
  const [ui, patch] = useReducer(merge, { palette: false, dialog: null, waiting: null, leaving: false, leaveFailed: false, presenting: false })
  const { palette, dialog, waiting } = ui
  const setPalette = (open: boolean) => patch({ palette: open })
  const setDialog = (next: Dialog) => patch({ dialog: next })
  const collab = useCollab({ fileId: editor.file.id, revision: controller.currentRevision(), userId, host: session })
  useRunWhen(true, () => slot.attach({ connection: collab.connectionNow, begin: collab.beginSave, done: collab.finishSave }))
  const phase = useSharedMode({ session, controller, collab, autocorrect: editor.kind === 'document' ? autocorrectPreferred() : null, onWaiting: (by) => patch({ waiting: by }) })
  const live = phase === 'shared'
  useRunWhen(live && collab.status === 'reset', onReopen)
  const closed = collab.status === 'revoked' || collab.status === 'view' || (live && collab.status === 'reset')
  useRunWhen(closed, () => {
    session.routeThrough(null)
  })
  const t = useT()
  useSubscription(session.subscribe, () => collab.setFocus(focusOf(session.view(), false)))
  const readOnly = editor.permission === 'view' || editor.readOnly !== null || collab.permission === 'view'
  const you = collab.you?.connection ?? null
  const back = async () => {
    if (ui.leaving) return
    patch({ leaving: true, leaveFailed: false })
    try {
      let saved = true
      if (live) {
        await collab.drain()
        const current = collab.getSnapshot()
        if (current.pending > 0) saved = false
        else if (current.head > current.saved) saved = await collab.checkpoint()
      } else {
        controller.flush()
        const result = await controller.whenSettled({ stopOnRetrying: true })
        saved = result.kind === 'saved'
      }
      if (!saved) {
        patch({ leaving: false, leaveFailed: true })
        return
      }
      router.visit(returnPath(editor.parentId, editor.file.id), { onFinish: () => patch({ leaving: false }) })
    } catch {
      patch({ leaving: false, leaveFailed: true })
    }
  }
  return (
    <div className="flex h-dvh flex-col bg-background text-foreground" data-testid="engine-root" data-collab={collab.status} data-mode={phase} data-generation={generation} data-pending={collab.pending} data-head={collab.head} data-saved={collab.saved}>
      <EngineHeader editor={editor} status={live ? collabStatus(collab.pending, collab.head, collab.saved) : status} readOnly={readOnly} roster={collab.roster} youConnection={you} onPalette={() => setPalette(true)} onShare={() => setDialog('share')} onHistory={() => setDialog('versions')} onPresent={() => patch({ presenting: true })} onBack={() => void back()} leaving={ui.leaving} />
      {ui.leaveFailed ? <div className="px-3 pb-2"><Callout tone="warning">{t('office.header.leaveFailed')}</Callout></div> : null}
      {waiting !== null ? <div className="px-3 pb-2"><Callout>{t('editor.lockWaiting', { name: waiting })}</Callout></div> : null}
      {editor.readOnly ? <div className="px-3 pb-2"><Callout tone="warning" title={t('office.readonly')}>{editor.readOnly.message}</Callout></div> : null}
      <div className="flex min-h-0 flex-1" inert={ui.leaving}>
        <div className="min-h-0 min-w-0 flex-1">
          <EditorHost session={session} adapter={profileOf(editor).adapter} readOnly={readOnly} label={editor.file.name} labels={labels} collab={live} paletteOpen={palette} onPaletteOpenChange={setPalette} remotes={marksOf(collab.roster, you)} />
        </div>
        <CompanionRail />
      </div>
      {ui.presenting ? <SlideShow session={session} onExit={() => patch({ presenting: false })} /> : null}
      {dialog === 'share' ? <ShareDialog entry={editor.file} onClose={() => setDialog(null)} /> : null}
      {dialog === 'versions' ? <VersionsDialog fileId={editor.file.id} canRestore={editor.permission === 'edit'} onClose={() => setDialog(null)} onRestored={() => router.reload({ only: ['editor'] })} /> : null}
    </div>
  )
}

export default function EnginePage({ editor }: { editor: OfficeEditorProps }) {
  const labels = useEditorLabels()
  const t = useT()
  const page = usePage()
  const pluginEditors = page.props.pluginEditors ?? []
  const isAdmin = page.props.me?.isAdmin ?? false
  const [generation, reopen] = useReducer((count: number) => count + 1, 0)
  const load = useEngineSession(editor.file.id * 1000 + generation, () => start(editor, generation, pluginEditors))
  if (load.kind === 'loading' || load.kind === 'failed' || (load.kind === 'ready' && load.extra.generation !== generation)) {
    const failed = load.kind === 'failed'
    const mark = kindMark(editor.kind)
    return (
      <div className="flex h-dvh flex-col bg-background text-foreground">
        <TopBar busy={!failed}>
          <IconLink href={returnPath(editor.parentId, editor.file.id)} icon={ArrowLeftIcon} label={t('office.header.back')} />
          <InstanceMark />
          <Icon icon={mark.icon} size={18} className={`shrink-0 ${mark.tone}`} />
          <span className="min-w-0 flex-1 truncate px-1.5 text-sm font-semibold">{editor.file.name}</span>
          <BarEnd>
            <SuiteBarControls current="files" />
          </BarEnd>
        </TopBar>
        {failed ? (
          <div className="flex flex-col items-start gap-3 p-6">
            <Callout tone="warning">{t('office.header.loadFailed')}</Callout>
            <div className="flex gap-2">
              <Button variant="filled" onClick={reopen}>{t('office.header.retry')}</Button>
              {isAdmin ? <Button variant="tonal" href="/admin/store">{t('admin.store.title')}</Button> : null}
              <Button onClick={() => triggerDownload(`/files/${editor.file.id}/content?download=1`)}>{t('office.cmd.download')}</Button>
            </div>
          </div>
        ) : (
          <div className="flex min-h-0 flex-1 flex-col">
            <div className="flex h-9 items-center gap-3 border-b border-border bg-sidebar px-4">
              <Skeleton className="h-3.5 w-14" />
              <Skeleton className="h-3.5 w-14" />
              <Skeleton className="h-3.5 w-14" />
              <Skeleton className="h-3.5 w-14" />
            </div>
            <div className="flex h-toolbar items-center gap-2 border-b border-border bg-background px-4">
              <Skeleton className="h-6 w-28" />
              <Skeleton className="h-6 w-24" />
              <Skeleton className="h-6 w-20" />
              <Skeleton className="h-6 w-32" />
            </div>
            <div className="flex min-h-0 flex-1 flex-col items-center overflow-hidden bg-muted px-4 py-8 dark:bg-sidebar">
              <p role="status" className="mb-4 text-xs text-muted-foreground">{labels.loading}</p>
              <Card className="w-full max-w-180 p-6 shadow-xs">
                <Skeleton rows={8} />
              </Card>
            </div>
          </div>
        )}
      </div>
    )
  }
  return <Ready key={generation} editor={editor} session={load.session} extra={load.extra} generation={generation} onReopen={reopen} />
}
