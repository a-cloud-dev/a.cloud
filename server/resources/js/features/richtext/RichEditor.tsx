import { useRef, useState, useSyncExternalStore } from 'react'
import { LinkDialog, TableControls, insertImageBlock, setLink } from '@/features/office'
import { cn } from '@/ui/cn'
import { later } from '@/ui/timers'
import { FilePicker } from '@/ui/FilePicker'
import { notifyError } from '@/ui/hooks/snackbar'
import { useT } from '@/i18n'
import { FormatBar } from './FormatBar'
import { StatusDialog } from './StatusDialog'
import { Toolbar } from './Toolbar'
import { TriggerMenus } from './TriggerMenus'
import { insertDue, insertEmbed, insertPageLink, insertStatus, typeText } from './blocks'
import { DueDialog } from './DueDialog'
import { EmbedDialog } from './EmbedDialog'
import { WikiDesignLinkPrompt } from './WikiDesignLinkPrompt'
import type { RichEngine } from './engine'
import type { SlashActions } from './slash'
import styles from './richtext.module.css'

type Props = {
  rich: RichEngine
  editable: boolean
  compact?: boolean
  mentions?: boolean
  onComment?: (quote: string, blockId: string | null) => void
  attach?: (file: File) => Promise<{ url: string; name: string; mime: string }>
}

type Dialog = 'link' | 'status' | 'due' | 'file' | 'issue' | null

export function RichEditor({ rich, editable, compact = false, mentions = true, onComment, attach }: Props) {
  const t = useT()
  const picker = useRef<HTMLInputElement>(null)
  const { engine, triggers } = rich
  const [dialog, setDialog] = useState<Dialog>(null)
  const state = useSyncExternalStore(engine.subscribe, engine.getToolbar, engine.getToolbar)
  const actions: SlashActions = { status: () => setDialog('status'), mention: () => void engine.exec(typeText('@')), page: () => void engine.exec(typeText('[[')), due: () => setDialog('due'), file: () => setDialog('file'), issue: () => setDialog('issue'), attach: attach ? () => picker.current?.click() : undefined }
  const upload = (files: FileList) => {
    const file = files[0]
    if (!file || !attach) return
    attach(file).then(
      async (saved) => {
        if (!saved.mime.startsWith('image/')) {
          const { from, to } = engine.getState().selection
          engine.exec(insertPageLink(saved.url, saved.name, { from, to }))
          return
        }
        const size = await createImageBitmap(file).then((bitmap) => ({ width: bitmap.width, height: bitmap.height }), () => ({ width: 480, height: 270 }))
        const scale = Math.min(1, 480 / Math.max(1, size.width))
        engine.exec(insertImageBlock(saved.url, Math.round(size.width * scale), Math.round(size.height * scale), saved.name))
      },
      () => notifyError(t('wiki.attach.failed')),
    )
  }
  const closeDialog = () => {
    setDialog(null)
    later(() => engine.getView()?.focus(), 80)
  }
  const comment = () => {
    const view = engine.getView()
    if (!view || !onComment) return
    const { from, to, $from } = view.state.selection
    const id = $from.parent.attrs.id
    onComment(view.state.doc.textBetween(from, to, ' '), typeof id === 'string' ? id : null)
  }
  return (
    <div className={`${styles.root} ${compact ? styles.compact : ''}`}>
      {editable ? (
        <div className={cn('sticky z-10 mb-3 border-b border-border bg-background py-1', compact ? 'top-0' : 'top-toolbar')}>
          <Toolbar engine={engine} actions={actions} compact={compact} onLink={() => setDialog('link')} />
        </div>
      ) : null}
      {editable && !compact ? <WikiDesignLinkPrompt engine={engine} /> : null}
      <div className="relative">
        <div ref={(element: HTMLElement | null) => engine.attach(element)} />
        {editable ? <TableControls engine={engine} zoom={1} /> : null}
      </div>
      {editable ? <FormatBar engine={engine} onLink={() => setDialog('link')} onComment={onComment ? comment : undefined} /> : null}
      {!editable && onComment ? <FormatBar engine={engine} onLink={() => undefined} onComment={comment} /> : null}
      {editable && attach ? <FilePicker ref={picker} onFiles={upload} /> : null}
      {editable ? <TriggerMenus engine={engine} store={triggers} actions={actions} mentions={mentions} /> : null}
      {dialog === 'link' ? (
        <LinkDialog
          initial={state.link ?? ''}
          canRemove={state.link !== null}
          onApply={(href) => {
            engine.exec(setLink(href))
            closeDialog()
          }}
          onRemove={() => {
            engine.exec(setLink(null))
            closeDialog()
          }}
          onClose={() => closeDialog()}
        />
      ) : null}
      {dialog === 'due' ? (
        <DueDialog
          onApply={(date) => {
            engine.exec(insertDue(date))
            closeDialog()
          }}
          onClose={() => closeDialog()}
        />
      ) : null}
      {dialog === 'file' || dialog === 'issue' ? (
        <EmbedDialog
          kind={dialog}
          onPick={(embed) => {
            engine.exec(insertEmbed(embed.name, embed.attrs))
            closeDialog()
          }}
          onClose={() => closeDialog()}
        />
      ) : null}
      {dialog === 'status' ? (
        <StatusDialog
          onApply={(text, color) => {
            engine.exec(insertStatus(text, color, null))
            closeDialog()
          }}
          onClose={() => closeDialog()}
        />
      ) : null}
    </div>
  )
}
