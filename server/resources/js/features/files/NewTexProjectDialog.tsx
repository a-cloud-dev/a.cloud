import { useState, type FormEvent } from 'react'
import { router } from '@inertiajs/react'
import type { CreateTexProjectResponse, TexProjectTemplate } from '@/types/api'
import { call, HttpFailure } from '@/http/client'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Dialog, DialogActions } from '@/ui/Dialog'
import { SelectField, TextField } from '@/ui/Fields'
import { texTemplates } from './texProject'

export function NewTexProjectDialog({ onClose }: { onClose: () => void }) {
  const t = useT()
  const [state, setState] = useState<{ name: string; template: TexProjectTemplate; error: string | null; busy: boolean }>({
    name: '', template: 'blank', error: null, busy: false,
  })
  const { name, template, error, busy } = state

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!name.trim() || busy) return
    setState((current) => ({ ...current, busy: true, error: null }))
    try {
      const result = await call<CreateTexProjectResponse>('post', '/files/tex-projects', { name: name.trim(), template })
      onClose()
      router.visit(`/files/${result.mainId}/edit/tex`)
    } catch (cause) {
      const message = cause instanceof HttpFailure && cause.status !== 0 ? cause.message : t('error.network')
      setState((current) => ({ ...current, error: message, busy: false }))
    }
  }

  return (
    <Dialog open onOpenChange={(open) => { if (!open && !busy) onClose() }} title={t('files.tex.title')}>
      <form onSubmit={submit} className="grid gap-3">
        <TextField label={t('files.tex.name')} value={name} onChange={(event) => {
          const value = event.currentTarget.value
          setState((current) => ({ ...current, name: value }))
        }} autoFocus required error={error} />
        <SelectField label={t('files.tex.template')} value={template} onChange={(event) => {
          const selected = texTemplates.find((item) => item === event.target.value)
          if (selected) setState((current) => ({ ...current, template: selected }))
        }}>
          {texTemplates.map((item) => <option key={item} value={item}>{t(`files.tex.${item}`)}</option>)}
        </SelectField>
        <p className="text-xs text-muted-foreground">{t('files.tex.path', { name: name.trim() || '…' })}</p>
        <DialogActions>
          <Button onClick={onClose} disabled={busy}>{t('common.cancel')}</Button>
          <Button type="submit" disabled={busy || !name.trim()}>{t('files.newFolder.create')}</Button>
        </DialogActions>
      </form>
    </Dialog>
  )
}
