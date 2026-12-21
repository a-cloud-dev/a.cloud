import { useState, useSyncExternalStore } from 'react'
import { XIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { Drawer } from '@/ui/Drawer'
import { Checkbox, SelectField, TextField } from '@/ui/Fields'
import { ResizablePane } from '@/ui/ResizablePane'
import type { AdapterContext } from '@/ui/editor/adapter'
import { useNarrow } from '@/ui/editor/chrome/SidePanel'
import { runCommand } from '@/ui/editor/model/run'
import { canWriteContents, CONTENTS_LEVELS, contentsOptions, type ContentsSetup } from './contents'

export function ContentsPanel({ session, readOnly, collab, onClose }: AdapterContext & { onClose: () => void }) {
  const t = useT()
  const narrow = useNarrow()
  const state = useSyncExternalStore(session.subscribe, session.state, session.state)
  const view = useSyncExternalStore(session.subscribe, session.view, session.view)
  const [form, set] = useState<ContentsSetup>({ title: '', levels: 3, pageNumbers: true, hyperlinks: true })
  const [status, setStatus] = useState<'idle' | 'busy' | 'failed'>('idle')
  const title = t('editor.cmd.references.toc')
  const options = contentsOptions(form, title)
  const writable = canWriteContents(readOnly, collab, state.selectedText, view.selection.length)
  const disabled = !writable || status === 'busy'
  const apply = async () => {
    if (disabled || !options) return
    setStatus('busy')
    await session.settled()
    if (!canWriteContents(readOnly, collab, session.state().selectedText, session.view().selection.length)) {
      setStatus('idle')
      return
    }
    const ok = await runCommand(session, 'references.toc', options).catch(() => false)
    if (!ok) {
      setStatus('failed')
      return
    }
    onClose()
  }
  const fields = (
    <form className="flex min-h-0 flex-col gap-3" onSubmit={(event) => { event.preventDefault(); void apply() }}>
      <div className="flex items-center justify-between">
        <h2 className="text-base font-semibold">{title}</h2>
        <IconButton small icon={XIcon} label={t('editor.find.close')} onClick={onClose} />
      </div>
      <TextField label={t('editor.contents.label')} helper={title} value={form.title} maxLength={1024} disabled={disabled} onChange={(event) => set({ ...form, title: event.target.value })} />
      <SelectField label={t('editor.contents.levels')} value={String(form.levels)} disabled={disabled} onChange={(event) => set({ ...form, levels: Number(event.target.value) })}>
        {CONTENTS_LEVELS.map((level) => <option key={level} value={level}>{level}</option>)}
      </SelectField>
      <Checkbox label={t('editor.contents.pages')} checked={form.pageNumbers} disabled={disabled} onChange={(event) => set({ ...form, pageNumbers: event.target.checked })} />
      <Checkbox label={t('editor.contents.links')} checked={form.hyperlinks} disabled={disabled} onChange={(event) => set({ ...form, hyperlinks: event.target.checked })} />
      <p role="status" className="text-sm text-muted-foreground">{readOnly || collab ? t('editor.contents.direct') : !writable ? t('editor.contents.selection') : status === 'failed' ? t('editor.contents.failed') : t('editor.contents.help')}</p>
      <Button type="submit" variant="filled" compact disabled={disabled || !options}>{t('editor.contents.apply')}</Button>
    </form>
  )
  if (narrow) return <Drawer open onOpenChange={(open) => { if (!open) onClose() }} title={title} side="right">{fields}</Drawer>
  return (
    <ResizablePane storageKey="word-contents" side="right" defaultWidth={304} minWidth={256} maxWidth={440} aria-label={title} className="overflow-y-auto border-l border-border bg-background p-3" onKeyDown={(event) => { if (event.key === 'Escape') onClose() }}>
      {fields}
    </ResizablePane>
  )
}
