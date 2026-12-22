import { useRef } from 'react'
import type { MailSenderView } from '@/types/api'
import { HttpFailure } from '@/http/client'
import { IconButton } from '@/ui/Button'
import { DockWindow } from '@/ui/DockWindow'
import { SelectField } from '@/ui/Fields'
import { FilePicker } from '@/ui/FilePicker'
import { TextArea, type TextAreaProps, type TextFormat } from '@/ui/TextArea'
import { useDebouncedCallback } from '@/ui/hooks/useDebouncedCallback'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { InlineInput, TagChip } from '@/ui/kit'
import { Button } from '@/ui/Button'
import { composeForm, mailApi } from '../data/mailApi'
import { fieldsOf, type Form, type SaveState } from '../model/form'
import { reload } from '../model/nav'
import { useMailT, type MailKey } from '../messages'
import { closeCompose, editCompose, saveInTurn, toggleLarge, toggleMinimized, type Compose } from '../state/compose'
import { FileNodePicker } from '@/ui/FileNodePicker'
import { httpApi } from '@/http/client'
import { RecipientField } from './RecipientField'
import { FolderOpenIcon, PaperclipIcon, SendIcon, Trash2Icon } from 'lucide-react'

type Props = { compose: Compose; senders: MailSenderView[] }

const ERRORS: Record<string, MailKey> = {
  address: 'mail.error.address',
  not_yours: 'mail.error.notYours',
  undeliverable: 'mail.error.undeliverable',
  too_large: 'mail.error.tooLarge',
  recipients: 'mail.error.recipients',
  too_many_recipients: 'mail.error.recipients',
}

function errorText(cause: unknown, t: ReturnType<typeof useMailT>): string {
  if (!(cause instanceof HttpFailure)) return t('mail.error.network')
  const key = ERRORS[cause.code]
  return t(key ?? 'mail.error.network')
}

async function searchFiles(query: string) {
  return (await httpApi.suggest(query)).entries.filter((entry) => !entry.isDir)
}

const FORMATS: readonly TextFormat[] = ['bold', 'italic', 'link', 'list', 'quote', 'image']

function formatTexts(t: ReturnType<typeof useMailT>): TextAreaProps['texts'] {
  return {
    toolbar: t('mail.format'),
    bold: t('mail.format.bold'),
    italic: t('mail.format.italic'),
    link: t('mail.format.link'),
    list: t('mail.format.list'),
    quote: t('mail.format.quote'),
    image: t('mail.format.image'),
    linkPrompt: t('mail.format.linkPrompt'),
    linkText: t('mail.format.linkText'),
    boldText: t('mail.format.boldText'),
    italicText: t('mail.format.italicText'),
  }
}

const AUTOSAVE_MS = 2000

const SAVE_KEYS: Record<Exclude<SaveState, 'idle'>, MailKey> = { saving: 'mail.draft.saving', saved: 'mail.draft.saved', failed: 'mail.draft.failed' }

function Row({ label, value, onChange }: { label: string; value: string; onChange: (value: string) => void }) {
  return (
    <div className="border-b border-border">
      <InlineInput variant="plain" label={label} value={value} onChange={(event) => onChange(event.target.value)} startIcon={<span className="w-12 shrink-0 -translate-y-1 text-base text-subtle">{label}</span>} />
    </div>
  )
}

export function ComposeWindow({ compose, senders }: Props) {
  const t = useMailT()
  const picker = useRef<HTMLInputElement>(null)
  const { init, form, drafts, large, minimized } = compose
  const { from, to, cc, bcc, subject, body, files, kept, cloud, extra, busy, touched, saved, picking } = form
  const patch = (change: Partial<Form>) => editCompose(init.id, change)
  const fail = (cause: unknown) => notifyError(errorText(cause, t))
  const persist = async (next: Form): Promise<boolean> => {
    const done = await saveInTurn(drafts, async (last) => {
      patch({ saved: 'saving' })
      return (await mailApi.saveDraft(composeForm(fieldsOf(next, init, last), next.files, next.inline))).draft
    })
    patch({ saved: done ? 'saved' : 'failed' })
    return done
  }
  const autosave = useDebouncedCallback((next: Form) => void persist(next), AUTOSAVE_MS)
  const edit = (change: Partial<Form>) => {
    patch({ ...change, touched: true, saved: 'idle' })
    autosave({ ...form, ...change, touched: true })
  }
  const send = async () => {
    patch({ busy: true })
    await drafts.queue
    try {
      await mailApi.send(composeForm(fieldsOf(form, init, drafts.last), files, form.inline))
      closeCompose()
      notify(t('mail.sent'))
      reload()
    } catch (cause) {
      fail(cause)
      patch({ busy: false })
    }
  }
  const close = async () => {
    if (!touched) return closeCompose()
    patch({ busy: true })
    if (!(await persist(form))) return patch({ busy: false })
    notify(t('mail.draft.saved'))
    closeCompose()
    reload()
  }
  const discard = async () => {
    await drafts.queue
    const current = drafts.last
    if (current) await mailApi.move({ mailboxId: current.mailboxId, uids: [current.uid], threadId: null, to: 'delete', targetId: null }).catch(fail)
    closeCompose()
    reload()
  }
  return (
    <>
      {picking ? (
        <FileNodePicker
          title={t('mail.attachFromFiles')}
          placeholder={t('mail.files.search')}
          emptyText={t('mail.files.none')}
          search={searchFiles}
          onClose={() => patch({ picking: false })}
          onPick={(entry) => {
            patch({ picking: false })
            if (!cloud.some((other) => other.id === entry.id)) edit({ cloud: [...cloud, { id: entry.id, name: entry.name }] })
          }}
        />
      ) : null}
      <DockWindow
        label={t('mail.compose')}
        title={subject || t('mail.compose.new')}
        minimized={minimized}
        large={large}
        busy={busy}
        onClose={() => void close()}
        onMinimize={toggleMinimized}
        onEnlarge={toggleLarge}
        onKeys={{ 'mod+Enter': () => void send() }}
        texts={{ minimize: t('mail.compose.minimize'), enlarge: t('mail.compose.enlarge'), close: t('mail.compose.close') }}
        footer={
          <>
            <Button variant="filled" icon={SendIcon} disabled={busy} onClick={() => void send()}>
              {t('mail.send')}
            </Button>
            <FilePicker ref={picker} multiple onFiles={(list) => edit({ files: [...files, ...Array.from(list)] })} />
            <IconButton icon={PaperclipIcon} label={t('mail.attach')} onClick={() => picker.current?.click()} />
            <IconButton icon={FolderOpenIcon} label={t('mail.attachFromFiles')} onClick={() => patch({ picking: true })} />
            <span className="flex-1 truncate text-right text-sm text-subtle" role="status">
              {saved === 'idle' ? '' : t(SAVE_KEYS[saved])}
            </span>
            <IconButton icon={Trash2Icon} label={t('mail.discard')} onClick={() => void discard()} />
          </>
        }
      >
        {senders.length > 1 ? (
          <div className="border-b border-border px-2 py-1">
            <SelectField label={t('mail.from')} value={from} onChange={(event) => edit({ from: event.target.value })}>
              {senders.map((sender) => (
                <option key={sender.address} value={sender.address}>
                  {sender.name} &lt;{sender.address}&gt;
                </option>
              ))}
            </SelectField>
          </div>
        ) : null}
        <RecipientField label={t('mail.to')} value={to} onChange={(value) => edit({ to: value })} onExtra={extra ? null : () => patch({ extra: true })} />
        {extra ? (
          <>
            <RecipientField label={t('mail.cc')} value={cc} onChange={(value) => edit({ cc: value })} />
            <RecipientField label={t('mail.bcc')} value={bcc} onChange={(value) => edit({ bcc: value })} />
          </>
        ) : null}
        <Row label={t('mail.subject')} value={subject} onChange={(value) => edit({ subject: value })} />
        <TextArea label={t('mail.body')} value={body} onChange={(value, picture) => edit({ body: value, inline: picture ? [...form.inline, picture] : form.inline })} formats={FORMATS} images={form.inline.length} autoFocus={Boolean(init.to)} texts={formatTexts(t)} />
        {kept.length + files.length + cloud.length > 0 ? (
          <ul className="m-0 flex list-none flex-wrap gap-1 px-3 pb-2">
            {kept.map((item) => (
              <li key={`k${item.index}`}>
                <TagChip label={item.name} onDelete={() => edit({ kept: kept.filter((other) => other.index !== item.index) })} />
              </li>
            ))}
            {cloud.map((file) => (
              <li key={`c${file.id}`}>
                <TagChip label={file.name} onDelete={() => edit({ cloud: cloud.filter((other) => other.id !== file.id) })} />
              </li>
            ))}
            {files.map((file, at) => (
              <li key={`f${at}`}>
                <TagChip label={file.name} onDelete={() => edit({ files: files.filter((_, index) => index !== at) })} />
              </li>
            ))}
          </ul>
        ) : null}
      </DockWindow>
    </>
  )
}
