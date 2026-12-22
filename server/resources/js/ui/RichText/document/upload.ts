import { notifyError } from '../../hooks/snackbar'
import type { Attached } from '../editor/RichEditor'
import type { RichTextLabels } from '../labels'
import { MAX_UPLOAD_BYTES, UPLOAD_TYPES } from './limits'

export type RichTextUpload = { src: string; name?: string }

type Upload = (file: File) => Promise<RichTextUpload>

export function imageUpload(upload: Upload, labels: RichTextLabels): (file: File) => Promise<Attached | null> {
  return async (file) => {
    const refusal = !UPLOAD_TYPES.includes(file.type) ? labels['upload.type'] : file.size > MAX_UPLOAD_BYTES ? labels['upload.size'] : null
    if (refusal !== null) {
      notifyError(refusal)
      return null
    }
    const saved = await upload(file)
    return { url: saved.src, name: saved.name ?? file.name, mime: file.type }
  }
}
