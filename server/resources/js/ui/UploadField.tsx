import { useId, useRef } from 'react'
import { createPortal } from 'react-dom'
import { useT } from '@/i18n'
import { PaperclipIcon, UploadIcon } from 'lucide-react'
import { Button, IconButton } from './Button'
import { accepts } from './accepts'
import { useFilePaste } from './filePaste'
import { UploadRows } from './UploadRows'
import { isPending, uploadedOf, useFieldUploads, type Upload, type UploadItem, type Uploaded } from './useFieldUploads'

type Props = {
  label: string
  accept?: string
  multiple?: boolean
  disabled?: boolean
  error?: string
  foot?: { rowsAt: HTMLElement | null } | null
  upload: Upload
  onChange: (files: Uploaded[]) => void
}

export function UploadField({ label, accept, multiple = false, disabled, error, foot, upload, onChange }: Props) {
  const labelId = useId()
  const input = useRef<HTMLInputElement>(null)
  const tell = (now: readonly UploadItem[]) => {
    if (!now.some(isPending)) onChange(uploadedOf(now))
  }
  const t = useT()
  const { items, add, remove } = useFieldUploads(upload, t('upload.failed'), (now) => {
    if (now.some((item) => item.id !== undefined)) tell(now)
  })

  const place = useRef<HTMLDivElement>(null)
  useFilePaste(place, !disabled, (files) =>
    files.slice(0, multiple ? undefined : 1).forEach((file) => add(file, { replace: !multiple, refused: accepts(accept, file) ? undefined : t('plugin.upload.refused') })),
  )
  const choose = t(multiple ? 'plugin.upload.chooseMany' : 'plugin.upload.choose')
  const open = () => input.current?.click()
  const picker = (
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
  )
  const chosen = (
    <>
      <UploadRows items={items} remove={(key) => tell(remove(key))} />
      {error ? <p role="alert" className="text-sm text-destructive">{error}</p> : null}
    </>
  )
  if (foot)
    return (
      <>
        <div ref={place} className="contents">
          {picker}
          <IconButton icon={PaperclipIcon} label={label || choose} disabled={disabled} onClick={open} />
        </div>
        {foot.rowsAt ? createPortal(chosen, foot.rowsAt) : null}
      </>
    )
  return (
    <div ref={place} role="group" aria-labelledby={label ? labelId : undefined} aria-label={label ? undefined : choose} className="flex w-full flex-col items-start gap-2">
      {label ? <span id={labelId} className="text-sm font-medium">{label}</span> : null}
      {picker}
      <Button variant="outlined" type="button" icon={UploadIcon} disabled={disabled} onClick={open}>
        {choose}
      </Button>
      {chosen}
    </div>
  )
}
