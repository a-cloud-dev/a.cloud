import { useState, type ReactNode } from 'react'
import { Dialog } from '@/ui/Dialog'
import { FileTypeIcon } from '@/ui/FileTypeIcon'
import { SearchField, RowButton } from '@/ui/kit'
import { useDebounced } from '@/ui/hooks/useDebounced'
import { useLoadOnChange } from '@/ui/hooks/useLoadOnChange'

export type PickableFile = { id: number; name: string; mime: string; isDir?: boolean }

type Props = { title: string; description?: string; placeholder: string; emptyText: string; nothingYet: string; search: (query: string) => Promise<PickableFile[]>; onPick: (entry: PickableFile) => void; footer?: ReactNode; onClose: () => void }

export function FileNodePicker({ title, description, placeholder, emptyText, nothingYet, search, onPick, footer, onClose }: Props) {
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
      {footer}
    </Dialog>
  )
}
