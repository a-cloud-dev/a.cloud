import { useState } from 'react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { TextareaField } from '@/ui/Fields'

type Props = {
  original?: string
  busy?: boolean
  onCancel: () => void
  onSubmit: (characters: string) => void
  onCloseAutoFocus: (event: Event) => void
}

export function DesignTextDialog({ original, busy, onCancel, onSubmit, onCloseAutoFocus }: Props) {
  const t = useT()
  const [draft, setCharacters] = useState<string | null>(null)
  const characters = draft ?? original ?? ''
  const editing = original !== undefined
  const allowed = characters !== original && (editing || characters.trim().length > 0) && new TextEncoder().encode(characters).byteLength <= 16_384
  const submit = () => { if (!busy && allowed) onSubmit(characters) }

  return (
    <Dialog open onOpenChange={(open) => { if (!open && !busy) onCancel() }}
      onCloseAutoFocus={onCloseAutoFocus}
      title={t(editing ? 'design.workspace.editText' : 'design.workspace.addText')}
      description={t('design.workspace.textDialogHint')}
      actions={(
        <>
          <Button compact variant="text" disabled={busy} onClick={onCancel}>{t('office.common.cancel')}</Button>
          <Button compact disabled={busy || !allowed} onClick={submit}>{t(editing ? 'design.workspace.applyText' : 'design.workspace.insertText')}</Button>
        </>
      )}>
      <TextareaField label={t('design.workspace.textContent')} rows={4} maxLength={16_384}
        value={characters} disabled={busy} onChange={(event) => setCharacters(event.currentTarget.value)}
        onKeyDown={(event) => {
          if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
            event.preventDefault()
            submit()
          }
        }} />
    </Dialog>
  )
}
