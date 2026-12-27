import { useRef, useState } from 'react'

export type Uploaded = { id: string; name: string; size: number }

export type UploadItem = { key: number; name: string; size: number; percent: number; id?: string; failed?: string }

export type Upload = (file: File, onProgress: (percent: number) => void) => Promise<string>

export const uploadedOf = (items: readonly UploadItem[]): Uploaded[] => items.flatMap(({ id, name, size }) => (id === undefined ? [] : [{ id, name, size }]))

export const isPending = (item: UploadItem): boolean => item.id === undefined && item.failed === undefined

export type Apply = (change: (before: readonly UploadItem[]) => readonly UploadItem[]) => readonly UploadItem[]

export function useFieldUploads(upload: Upload, failedText: string, settled: (items: readonly UploadItem[], apply: Apply) => void) {
  const list = useRef<readonly UploadItem[]>([])
  const count = useRef(0)
  const [items, setItems] = useState<readonly UploadItem[]>([])

  const apply: Apply = (change) => {
    list.current = change(list.current)
    setItems(list.current)
    return list.current
  }
  const patch = (key: number, changes: Partial<UploadItem>) => apply((before) => before.map((item) => (item.key === key ? { ...item, ...changes } : item)))

  const add = (file: File, options: { replace?: boolean; refused?: string } = {}) => {
    const key = (count.current += 1)
    apply((before) => [...(options.replace ? [] : before), { key, name: file.name, size: file.size, percent: 0, failed: options.refused }])
    if (options.refused !== undefined) return
    upload(file, (percent) => patch(key, { percent })).then(
      (id) => settled(patch(key, { id, percent: 100 }), apply),
      (cause: unknown) => {
        console.warn(`upload failed: ${String(cause)}`)
        settled(patch(key, { failed: failedText }), apply)
      },
    )
  }
  const remove = (key: number) => apply((before) => before.filter((item) => item.key !== key))

  return { items, add, apply, remove }
}
