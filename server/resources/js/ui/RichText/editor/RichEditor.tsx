import { useRef, useState, useSyncExternalStore, type ClipboardEvent, type ReactNode } from 'react'
import { TextSelection } from 'prosemirror-state'
import { pastedFiles } from '../../filePaste'
import { FilePicker } from '../../FilePicker'
import { cn } from '../../cn'
import { notifyError } from '../../dom/snackbar'
import { useSessionGuard } from './useSessionGuard'
import { later } from '../../timers'
import { insertPageLink } from '../blocks/blocks'
import { insertText } from '../commands/insert'
import { insertImageBlock } from '../commands/image'
import type { RichEngine } from '../engine/richEngine'
import { Surface } from '../engine/Surface'
import { ToolsFrame, type Room } from '../ToolsFrame'
import { tNow } from '@/i18n'
import styles from '../richtext.module.css'
import { TableControls } from '../table/TableControls'
import { Dialogs, type OpenDialog } from './Dialogs'
import { FormatBar } from './FormatBar'
import { Toolbar } from './Toolbar'
import { TriggerMenus, type MentionFeed } from './TriggerMenus'
import type { AppBlock } from '../plugins/appBlocks'
import type { RichSources } from './hits'
import type { SlashActions } from './slash'

const MAX_IMAGE_WIDTH = 480
const FOCUS_DELAY_MS = 80

export type Attached = { url: string; name: string; mime: string }

type Props = Room & {
  rich: RichEngine
  editable: boolean
  notice?: ReactNode
  sources?: Partial<RichSources>
  feed?: MentionFeed
  compact?: boolean
  accept?: string
  attach?: (file: File) => Promise<Attached | null>
  onComment?: (quote: string, blockId: string | null) => void
  blocks?: readonly AppBlock[]
}

async function fitted(file: File): Promise<{ width: number; height: number }> {
  const size = await createImageBitmap(file).then((bitmap) => ({ width: bitmap.width, height: bitmap.height }), () => ({ width: MAX_IMAGE_WIDTH, height: 270 }))
  const scale = Math.min(1, MAX_IMAGE_WIDTH / Math.max(1, size.width))
  return { width: Math.round(size.width * scale), height: Math.round(size.height * scale) }
}

export function RichEditor({ rich, editable, notice, sources = {}, feed, compact = false, accept, attach, onComment, blocks, fills = false, tools }: Props) {
  const picker = useRef<HTMLInputElement>(null)
  const { engine, triggers } = rich
  const openSession = useSessionGuard(engine, editable)
  const [dialog, setDialog] = useState<OpenDialog>(null)
  const state = useSyncExternalStore(engine.subscribe, engine.getToolbar, engine.getToolbar)
  const actions: SlashActions = {
    status: () => setDialog('status'),
    due: () => setDialog('due'),
    mention: sources.people || feed ? () => void engine.exec(insertText('@')) : undefined,
    page: sources.pages ? () => void engine.exec(insertText('[[')) : undefined,
    file: sources.files ? () => setDialog('file') : undefined,
    issue: sources.issues ? () => setDialog('issue') : undefined,
    attach: attach ? () => picker.current?.click() : undefined,
  }
  const insertFile = async (file: File) => {
    const stillOpen = openSession()
    const saved = await attach?.(file)
    if (!saved || !stillOpen()) return
    if (saved.mime.startsWith('image/')) {
      const { width, height } = await fitted(file)
      if (!stillOpen()) return
      engine.exec(insertImageBlock(saved.url, width, height, saved.name))
      return
    }
    const { from, to } = engine.getState().selection
    engine.exec(insertPageLink(saved.url, saved.name, { from, to }))
  }
  const insertAll = async (files: readonly File[]) => {
    for (const file of files) await insertFile(file)
  }
  const upload = (files: readonly File[]) => void insertAll(files).catch(() => notifyError(tNow('rt.attach.failed')))
  const paste = (event: ClipboardEvent) => {
    const files = pastedFiles(event.nativeEvent)
    if (files.length === 0) return
    event.preventDefault()
    event.stopPropagation()
    upload(files)
  }
  const closeDialog = () => {
    setDialog(null)
    later(() => engine.getView()?.focus(), FOCUS_DELAY_MS)
  }
  const comment = () => {
    const view = engine.getView()
    if (!view || !onComment) return
    const { from, to, $from } = view.state.selection
    const id = $from.parent.attrs.id
    onComment(view.state.doc.textBetween(from, to, ' '), typeof id === 'string' ? id : null)
    view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, to)))
  }
  return (
    <div data-typing-area={editable || undefined} className={cn(styles.root, 'flex flex-col', compact && styles.compact, fills && cn(styles.fills, 'grow'))}>
      <div onPasteCapture={editable && attach ? paste : undefined} className={cn('relative', fills && 'flex grow flex-col')}>
        <Surface engine={engine} className={cn(fills && 'flex grow flex-col')} />
        {editable ? <TableControls engine={engine} /> : null}
      </div>
      {editable ? (
        <ToolsFrame fills={fills} tools={tools} className={cn('sticky py-1', tools === 'below' ? 'bottom-0 mt-3' : cn('mb-3', compact ? 'top-0' : 'top-toolbar'))}>
          <Toolbar engine={engine} actions={actions} onLink={() => setDialog('link')} />
          {notice}
        </ToolsFrame>
      ) : null}
      {editable || onComment ? <FormatBar engine={engine} editable={editable} onLink={() => (editable ? setDialog('link') : undefined)} onComment={onComment ? comment : undefined} /> : null}
      {editable && attach ? <FilePicker ref={picker} accept={accept} onFiles={(files) => upload([...files].slice(0, 1))} /> : null}
      {editable ? <TriggerMenus engine={engine} store={triggers} actions={actions} sources={sources} feed={feed} blocks={blocks} /> : null}
      <Dialogs open={dialog} engine={engine} link={state.link} sources={sources} onClose={closeDialog} />
    </div>
  )
}
