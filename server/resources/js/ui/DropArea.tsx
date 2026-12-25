import { UploadIcon } from 'lucide-react'
import { accepts } from './accepts'
import { usePageDrop } from './usePageDrop'
import { Icon } from './Icon'
import { UploadRows } from './UploadRows'
import { isPending, uploadedOf, useFieldUploads, type Upload, type Uploaded } from './useFieldUploads'

type Props = {
  label: string
  accept?: string
  disabled?: boolean
  texts: { failed: string; refused: string; remove: (name: string) => string }
  upload: Upload
  onDrop: (files: Uploaded[]) => void
}

export function DropArea({ label, accept, disabled = false, texts, upload, onDrop }: Props) {
  const { items, add, remove } = useFieldUploads(upload, texts.failed, (now, apply) => {
    if (now.some(isPending)) return
    const files = uploadedOf(now)
    if (files.length === 0) return
    apply((before) => before.filter((item) => item.id === undefined))
    onDrop(files)
  })
  const over = usePageDrop(!disabled, (files) => files.forEach((file) => add(file, { refused: accepts(accept, file) ? undefined : texts.refused })))

  return (
    <>
      {over ? (
        <div data-slot="drop-overlay" className="pointer-events-none fixed inset-2 z-1400 flex items-center justify-center rounded-lg bg-background/80 outline-2 -outline-offset-2 outline-primary outline-dashed">
          <p className="flex items-center gap-2 rounded-full bg-primary px-4 py-2 text-sm font-medium text-primary-foreground shadow-md">
            <Icon icon={UploadIcon} size={18} />
            {label}
          </p>
        </div>
      ) : null}
      {items.length > 0 ? (
        <section aria-label={label} className="fixed right-4 bottom-20 z-1300 flex max-h-64 w-80 max-w-[calc(100vw-2rem)] flex-col gap-2 overflow-y-auto rounded-md border border-border bg-card p-3 shadow-lg md:bottom-4">
          <UploadRows items={items} remove={remove} removeText={texts.remove} />
        </section>
      ) : null}
    </>
  )
}
