import { useState, type FormEvent, type ReactNode } from 'react'
import { FolderPlusIcon } from 'lucide-react'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { TextField } from '@/ui/Fields'
import { FileTypeIcon } from '@/ui/FileTypeIcon'
import { SearchField, RowButton } from '@/ui/kit'
import { useDebounced } from '@/ui/hooks/useDebounced'
import { useLoadOnChange } from '@/ui/hooks/useLoadOnChange'

export type PickableFile = { id: number; name: string; mime: string; isDir?: boolean }

type Creating = { label: string; suggested: string; confirm: string; onCreate: (name: string) => Promise<void> }

type Props = { title: string; description?: string; placeholder: string; emptyText: string; nothingYet: string; search: (query: string) => Promise<PickableFile[]>; onPick: (entry: PickableFile) => void; footer?: ReactNode; creating?: Creating; onClose: () => void }

export function FileNodePicker({ title, description, placeholder, emptyText, nothingYet, search, onPick, footer, creating, onClose }: Props) {
  const [text, setText] = useState('')
  const [found, setFound] = useState<{ query: string; entries: PickableFile[] } | null>(null)
  const query = useDebounced(text.trim(), 200)
  useLoadOnChange(query, () => void search(query).then((entries) => setFound({ query, entries })))
  const shown = found?.entries ?? []
  return (
    <Dialog open onOpenChange={(next) => (next ? undefined : onClose())} title={title} description={description} width={480}>
      <div className="mb-2">
        <SearchField label={placeholder} placeholder={placeholder} value={text} onChange={setText} inputProps={{ autoFocus: true }} />
      </div>
      <ul className="p-0 scroll-thin flex max-h-80 min-h-50 flex-col overflow-y-auto">
        {shown.map((entry) => (
          <li key={entry.id}>
            <RowButton className="h-9 px-2" onClick={() => onPick(entry)}>
              <FileTypeIcon mime={entry.mime} name={entry.name} isDir={entry.isDir ?? false} size={20} />
              <span className="truncate">{entry.name}</span>
            </RowButton>
          </li>
        ))}
        {found && found.entries.length === 0 ? <li className="p-4 text-sm text-muted-foreground">{found.query === '' ? nothingYet : emptyText}</li> : null}
      </ul>
      {creating ? <NewEntry {...creating} typed={text.trim()} /> : null}
      {footer}
    </Dialog>
  )
}

function NewEntry({ label, suggested, confirm, onCreate, typed }: Creating & { typed: string }) {
  const [state, setState] = useState<{ own: string | null; busy: boolean }>({ own: null, busy: false })
  const name = state.own ?? (typed || suggested)
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (state.busy || name.trim() === '') return
    setState({ own: state.own, busy: true })
    void onCreate(name.trim()).finally(() => setState({ own: state.own, busy: false }))
  }
  return (
    <form aria-label={label} className="flex items-end gap-2 pt-2" onSubmit={submit}>
      <TextField label={label} className="min-w-0 flex-1" value={name} maxLength={255} onChange={(event) => setState({ own: event.target.value, busy: state.busy })} />
      <Button type="submit" variant="outlined" icon={FolderPlusIcon} disabled={state.busy || name.trim() === ''}>{confirm}</Button>
    </form>
  )
}
