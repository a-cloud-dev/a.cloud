import { useId, useRef } from 'react'
import { UploadIcon } from 'lucide-react'
import { Button } from './Button'
import { UploadRows } from './UploadRows'
import { isPending, uploadedOf, useFieldUploads, type Upload, type UploadItem, type Uploaded } from './useFieldUploads'

export type { Uploaded }

type Props = {
  label: string
  accept?: string
  multiple?: boolean
  disabled?: boolean
  error?: string
  texts: { choose: string; failed: string; remove: (name: string) => string }
  upload: Upload
  onChange: (files: Uploaded[]) => void
}

export function UploadField({ label, accept, multiple = false, disabled, error, texts, upload, onChange }: Props) {
  const labelId = useId()
  const input = useRef<HTMLInputElement>(null)
  const tell = (now: readonly UploadItem[]) => {
    if (!now.some(isPending)) onChange(uploadedOf(now))
  }
  const { items, add, remove } = useFieldUploads(upload, texts.failed, (now) => {
    if (now.some((item) => item.id !== undefined)) tell(now)
  })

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
          picked.forEach((file) => add(file, { replace: !multiple }))
        }}
      />
      <Button variant="outlined" type="button" icon={UploadIcon} disabled={disabled} onClick={() => input.current?.click()}>
        {texts.choose}
      </Button>
      <UploadRows items={items} remove={(key) => tell(remove(key))} removeText={texts.remove} />
      {error ? <p role="alert" className="text-sm text-destructive">{error}</p> : null}
    </div>
  )
}
