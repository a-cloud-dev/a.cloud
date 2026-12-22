import { useId, useRef, useState } from 'react'
import { PaperclipIcon, UploadIcon, XIcon } from 'lucide-react'
import { Button, IconButton } from './Button'
import { Icon } from './Icon'
import { ProgressBar } from './ProgressBar'

export type Uploaded = { id: string; name: string; size: number }

type Item = { key: number; name: string; size: number; percent: number; id?: string; failed?: boolean }

type Props = {
  label: string
  accept?: string
  multiple?: boolean
  disabled?: boolean
  error?: string
  texts: { choose: string; failed: string; remove: (name: string) => string }
  upload: (file: File, onProgress: (percent: number) => void) => Promise<string>
  onChange: (files: Uploaded[]) => void
}

const done = (items: readonly Item[]): Uploaded[] => items.flatMap(({ id, name, size }) => (id === undefined ? [] : [{ id, name, size }]))

export function UploadField({ label, accept, multiple = false, disabled, error, texts, upload, onChange }: Props) {
  const labelId = useId()
  const input = useRef<HTMLInputElement>(null)
  const list = useRef<readonly Item[]>([])
  const count = useRef(0)
  const [items, setItems] = useState<readonly Item[]>([])

  const apply = (change: (before: readonly Item[]) => readonly Item[], report: boolean) => {
    list.current = change(list.current)
    setItems(list.current)
    if (report) onChange(done(list.current))
  }
  const patch = (key: number, changes: Partial<Item>, report = false) => apply((before) => before.map((item) => (item.key === key ? { ...item, ...changes } : item)), report)

  const start = (file: File) => {
    const key = (count.current += 1)
    apply((before) => [...(multiple ? before : []), { key, name: file.name, size: file.size, percent: 0 }], false)
    upload(file, (percent) => patch(key, { percent })).then(
      (id) => patch(key, { id, percent: 100 }, true),
      (cause: unknown) => {
        console.warn(`upload failed: ${String(cause)}`)
        patch(key, { failed: true })
      },
    )
  }

  return (
    <div role="group" aria-labelledby={labelId} className="flex w-full flex-col items-start gap-2">
      <span id={labelId} className="text-sm font-medium">{label}</span>
      <input
        ref={input}
        type="file"
        hidden
        tabIndex={-1}
        accept={accept}
        multiple={multiple}
        onChange={(event) => {
          const picked = [...(event.target.files ?? [])]
          event.target.value = ''
          picked.forEach(start)
        }}
      />
      <Button variant="outlined" type="button" icon={UploadIcon} disabled={disabled} onClick={() => input.current?.click()}>
        {texts.choose}
      </Button>
      {items.map((item) => (
        <div key={item.key} className="flex w-full items-center gap-2 text-sm">
          <Icon icon={PaperclipIcon} size={16} />
          <span className="min-w-0 flex-1 truncate">{item.name}</span>
          {item.failed ? <span role="alert" className="text-destructive">{texts.failed}</span> : null}
          {item.id === undefined && !item.failed ? <ProgressBar className="w-32" value={item.percent / 100} label={item.name} /> : null}
          <IconButton small icon={XIcon} label={texts.remove(item.name)} onClick={() => apply((before) => before.filter((other) => other.key !== item.key), true)} />
        </div>
      ))}
      {error ? <p role="alert" className="text-sm text-destructive">{error}</p> : null}
    </div>
  )
}
