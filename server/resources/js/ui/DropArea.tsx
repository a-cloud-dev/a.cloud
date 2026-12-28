import { useRef } from 'react'
import { UploadIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { accepts } from './accepts'
import { useFilePaste } from './filePaste'
import { usePageDrop } from './usePageDrop'
import { Icon } from './Icon'
import { UploadCorner } from './UploadCorner'
import { UploadRows } from './UploadRows'
import { isPending, uploadedOf, useFieldUploads, type Upload, type Uploaded } from './useFieldUploads'

type Props = {
  label: string
  accept?: string
  disabled?: boolean
  upload: Upload
  onDrop: (files: Uploaded[]) => void
}

export function DropArea({ label, accept, disabled = false, upload, onDrop }: Props) {
  const t = useT()
  const { items, add, remove } = useFieldUploads(upload, t('upload.failed'), (now, apply) => {
    if (now.some(isPending)) return
    const files = uploadedOf(now)
    if (files.length === 0) return
    apply((before) => before.filter((item) => item.id === undefined))
    onDrop(files)
  })
  const place = useRef<HTMLSpanElement>(null)
  const take = (files: File[]) => files.forEach((file) => add(file, { refused: accepts(accept, file) ? undefined : t('plugin.upload.refused') }))
  const over = usePageDrop(!disabled, take)
  useFilePaste(place, !disabled, take, true)

  return (
    <>
      <span ref={place} hidden />
      {over ? (
        <div data-slot="drop-overlay" className="pointer-events-none fixed inset-2 z-1400 flex items-center justify-center rounded-lg bg-background/80 outline-2 -outline-offset-2 outline-primary outline-dashed">
          <p className="flex items-center gap-2 rounded-full bg-primary px-4 py-2 text-sm font-medium text-primary-foreground shadow-md">
            <Icon icon={UploadIcon} size={18} />
            {label}
          </p>
        </div>
      ) : null}
      {items.length > 0 ? (
        <UploadCorner label={label}>
          <UploadRows items={items} remove={remove} />
        </UploadCorner>
      ) : null}
    </>
  )
}
