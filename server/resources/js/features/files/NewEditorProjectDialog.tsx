import { useState, type FormEvent } from 'react'
import { router } from '@inertiajs/react'
import type { CreateTexProjectResponse, PluginEditorView } from '@/types/api'
import { call, HttpFailure } from '@/http/client'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Dialog, DialogActions } from '@/ui/Dialog'
import { SelectField, TextField } from '@/ui/Fields'
import { texTemplates } from './texProject'

export function NewEditorProjectDialog({ editor, onClose }: { editor: PluginEditorView; onClose: () => void }) {
  const t = useT()
  const legacy = !editor.templates?.length
  const choices = legacy
    ? texTemplates.map((id) => ({ id, label: t(`files.tex.${id}`), folder: 'TeX', main: 'main.tex' }))
    : (editor.templates ?? []).map((item) => {
        const key = editor.pluginId === 'tex' && texTemplates.find((id) => id === item.id)
        return key ? { ...item, label: t(`files.tex.${key}`) } : item
      })
  const [state, setState] = useState<{ name: string; template: string; error: string | null; busy: boolean }>({
    name: '', template: choices[0]?.id ?? '', error: null, busy: false,
  })
  const { name, template, error, busy } = state

  const choice = choices.find((item) => item.id === template)
  const plugin = encodeURIComponent(editor.pluginId)
  const endpoint = legacy ? '/files/tex-projects' : `/files/plugin-projects/${plugin}/${encodeURIComponent(editor.id)}`

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!name.trim() || busy) return
    setState((current) => ({ ...current, busy: true, error: null }))
    try {
      const result = await call<CreateTexProjectResponse>('post', endpoint, { name: name.trim(), template })
      onClose()
      router.visit(`/files/${result.mainId}/edit/${plugin}`)
    } catch (cause) {
      const message = cause instanceof HttpFailure && cause.status !== 0 ? cause.message : t('error.network')
      setState((current) => ({ ...current, error: message, busy: false }))
    }
  }

  return (
    <Dialog open onOpenChange={(open) => { if (!open && !busy) onClose() }} title={t('files.project.title', { editor: editor.title })}>
      <form onSubmit={submit} className="grid gap-3">
        <TextField label={t('files.tex.name')} value={name} onChange={(event) => {
          const value = event.currentTarget.value
          setState((current) => ({ ...current, name: value }))
        }} autoFocus required error={error} />
        <SelectField label={t('files.tex.template')} value={template} onChange={(event) => {
          const selected = choices.find((item) => item.id === event.target.value)
          if (selected) setState((current) => ({ ...current, template: selected.id }))
        }}>
          {choices.map((item) => <option key={item.id} value={item.id}>{item.label}</option>)}
        </SelectField>
        <p className="text-xs text-muted-foreground">{choice && t('files.project.path', { path: `${choice.folder}/${name.trim() || '…'}/${choice.main}` })}</p>
        <DialogActions>
          <Button onClick={onClose} disabled={busy}>{t('common.cancel')}</Button>
          <Button type="submit" disabled={busy || !name.trim()}>{t('files.newFolder.create')}</Button>
        </DialogActions>
      </form>
    </Dialog>
  )
}
