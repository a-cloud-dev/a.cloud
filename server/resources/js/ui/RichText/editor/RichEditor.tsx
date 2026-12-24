import { useRef, useState, useSyncExternalStore, type ReactNode } from 'react'
import { TextSelection } from 'prosemirror-state'
import { FilePicker } from '../../FilePicker'
import { cn } from '../../cn'
import { notifyError } from '../../hooks/snackbar'
import { useSessionGuard } from '../../hooks/useSessionGuard'
import { later } from '../../timers'
import { insertChildList, insertPageLink, typeText } from '../blocks/blocks'
import { insertImageBlock } from '../commands/image'
import type { RichEngine } from '../engine/richEngine'
import { LabelProvider, type RichTextLabels } from '../labels'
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

type Props = {
  rich: RichEngine
  editable: boolean
  labels: RichTextLabels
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

export function RichEditor({ rich, editable, labels, notice, sources = {}, feed, compact = false, accept, attach, onComment, blocks }: Props) {
  const picker = useRef<HTMLInputElement>(null)
  const { engine, triggers } = rich
  const openSession = useSessionGuard(engine, editable)
  const [dialog, setDialog] = useState<OpenDialog>(null)
  const state = useSyncExternalStore(engine.subscribe, engine.getToolbar, engine.getToolbar)
  const actions: SlashActions = {
    status: () => setDialog('status'),
    due: () => setDialog('due'),
    children: rich.hasChildren ? () => void engine.exec(insertChildList()) : undefined,
    mention: sources.people || feed ? () => void engine.exec(typeText('@')) : undefined,
    page: sources.pages ? () => void engine.exec(typeText('[[')) : undefined,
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
  const upload = (files: FileList) => {
    const file = files[0]
    if (file) insertFile(file).catch(() => notifyError(labels['attach.failed']))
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
    <LabelProvider value={labels}>
      <div data-typing-area={editable || undefined} className={cn(styles.root, compact && styles.compact)}>
        {editable ? (
          <div className={cn('sticky z-10 mb-3 border-b border-border bg-background py-1', compact ? 'top-0' : 'top-toolbar')}>
            <Toolbar engine={engine} actions={actions} onLink={() => setDialog('link')} />
            {notice}
          </div>
        ) : null}
        <div className="relative">
          <div ref={(element: HTMLElement | null) => engine.attach(element)} />
          {editable ? <TableControls engine={engine} /> : null}
        </div>
        {editable || onComment ? <FormatBar engine={engine} editable={editable} onLink={() => (editable ? setDialog('link') : undefined)} onComment={onComment ? comment : undefined} /> : null}
        {editable && attach ? <FilePicker ref={picker} accept={accept} onFiles={upload} /> : null}
        {editable ? <TriggerMenus engine={engine} store={triggers} actions={actions} sources={sources} feed={feed} blocks={blocks} /> : null}
        <Dialogs open={dialog} engine={engine} link={state.link} sources={sources} onClose={closeDialog} />
      </div>
    </LabelProvider>
  )
}
