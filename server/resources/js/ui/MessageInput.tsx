import { useId, useReducer, useRef, type ClipboardEvent, type DragEvent, type KeyboardEvent } from 'react'
import { FolderOpenIcon, PaperclipIcon, SendIcon } from 'lucide-react'
import { AutoTextarea } from './AutoTextarea'
import { Frame } from './Box'
import { IconButton } from './Button'
import { EmojiPicker } from './EmojiPicker'
import { FileMenuButton } from './FileMenuButton'
import { cn } from './cn'
import { writeText } from './hooks/textSelection'
import { canSubmit, keyAction, shouldPing, wrapIndex } from './messageInput/keys'
import { AttachmentStrip, ContextStrip, ProgressStrip } from './messageInput/Notices'
import { inputReducer, inputWith } from './messageInput/state'
import { TriggerList } from './messageInput/TriggerList'
import { activeTrigger, insertItem, matchingItems } from './messageInput/triggers'
import type { InputTool, MessageInputProps, TriggerItem } from './messageInput/types'

export type { InputAttachment, InputContext, InputProgress, InputTool, MessageInputProps, Trigger, TriggerItem } from './messageInput/types'

function Tool({ tool, disabled, onFiles, onEmoji }: { tool: InputTool; disabled: boolean; onFiles: (files: File[]) => void; onEmoji: (emoji: string) => void }) {
  if (tool.kind === 'emoji') return <EmojiPicker label={tool.label} small onPick={onEmoji} />
  const extra = (tool.entries ?? []).map((entry) => ({ id: entry.id, label: entry.label, icon: entry.icon ? FolderOpenIcon : undefined, onSelect: entry.onSelect }))
  return <FileMenuButton icon={PaperclipIcon} label={tool.label} uploadLabel={tool.uploadLabel} extra={extra} disabled={disabled || tool.disabled} onPick={(file) => onFiles([file])} />
}

export function MessageInput({ label, placeholder, value = '', disabled = false, onSubmit, onTyping, onCancel, onFiles, context = null, triggers = [], attachments = [], progress = null, toolbar = [], texts }: MessageInputProps) {
  const listId = useId()
  const field = useRef<HTMLTextAreaElement>(null)
  const pinged = useRef<number | null>(null)
  const [state, dispatch] = useReducer(inputReducer, value, inputWith)
  if (state.source !== value) dispatch({ type: 'load', text: value })
  const { text, caret, active, dismissed, busy, failed } = state
  const open = dismissed ? null : activeTrigger(triggers, text, caret)
  const items = open ? matchingItems(open) : []
  const ready = canSubmit({ text, attachments: attachments.length, busy, uploading: progress?.state === 'running', disabled })

  const change = (next: string, position: number) => {
    dispatch({ type: 'edit', text: next, caret: position })
    const now = Date.now()
    if (onTyping && next !== '' && shouldPing(pinged.current, now)) {
      pinged.current = now
      onTyping()
    }
  }

  const pick = (item: TriggerItem | undefined) => {
    if (!open || !item) return
    const next = insertItem(text, open, caret, item)
    writeText(field.current, () => dispatch({ type: 'edit', ...next }), next.caret)
    field.current?.focus()
  }

  const addEmoji = (emoji: string) => {
    const end = caret + emoji.length
    writeText(field.current, () => change(text.slice(0, caret) + emoji + text.slice(caret), end), end)
  }

  const submit = async () => {
    if (!ready) return
    dispatch({ type: 'send' })
    const sent = await onSubmit(text).catch(() => false)
    if (sent) pinged.current = null
    dispatch(sent ? { type: 'sent', text } : { type: 'failed' })
  }

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    const action = keyAction({ key: event.key, shiftKey: event.shiftKey, isComposing: event.nativeEvent.isComposing }, items.length > 0)
    if (action === null || action === 'newline') return
    event.preventDefault()
    if (action === 'send') void submit()
    if (action === 'pick') pick(items[active])
    if (action === 'next' || action === 'previous') dispatch({ type: 'move', active: wrapIndex(active, action === 'next' ? 1 : -1, items.length) })
    if (action === 'close') dispatch({ type: 'dismiss' })
    if (action === 'cancel') onCancel?.()
  }

  const take = (files: File[]) => {
    if (files.length > 0 && !disabled) onFiles?.(files)
  }

  const onPaste = (event: ClipboardEvent) => {
    const files = [...event.clipboardData.files]
    if (files.length === 0 || !onFiles) return
    event.preventDefault()
    take(files)
  }

  const onDrop = (event: DragEvent) => {
    event.preventDefault()
    take([...event.dataTransfer.files])
  }

  return (
    <div data-slot="message-input" className="mb-safe-bottom shrink-0 px-4 pb-4 max-lg:px-2 max-lg:pb-2" onDragOver={(event) => event.preventDefault()} onDrop={onDrop}>
      <Frame tone="field" className={cn('relative', disabled && 'bg-muted')}>
        {open ? <TriggerList id={listId} label={open.trigger.label} emptyText={open.trigger.emptyText} items={items} active={active} onPick={pick} /> : null}
        {context ? <ContextStrip context={context} onClear={() => onCancel?.()} /> : null}
        {progress ? <ProgressStrip progress={progress} /> : null}
        {attachments.map((attachment) => (
          <AttachmentStrip key={attachment.id} attachment={attachment} />
        ))}
        {failed ? (
          <p role="alert" className="flex items-center gap-1.5 border-b border-border px-3 py-1.5 text-sm text-destructive">
            {texts.failed}
          </p>
        ) : null}
        <AutoTextarea
          ref={field}
          value={text}
          disabled={disabled}
          aria-label={label}
          aria-autocomplete={triggers.length > 0 ? 'list' : undefined}
          aria-controls={items.length > 0 ? listId : undefined}
          aria-activedescendant={items.length > 0 ? `${listId}-${active}` : undefined}
          placeholder={placeholder}
          onChange={(event) => change(event.target.value, event.target.selectionStart)}
          onSelect={(event) => dispatch({ type: 'caret', caret: event.currentTarget.selectionStart })}
          onKeyDown={onKeyDown}
          onPaste={onPaste}
        />
        <div className="flex h-control items-center gap-0.5 px-1">
          {toolbar.map((tool) => (
            <Tool key={tool.kind} tool={tool} disabled={disabled} onFiles={take} onEmoji={addEmoji} />
          ))}
          <span className="flex-1" />
          <IconButton small filled icon={SendIcon} label={texts.send} disabled={!ready} onClick={() => void submit()} />
        </div>
      </Frame>
    </div>
  )
}
