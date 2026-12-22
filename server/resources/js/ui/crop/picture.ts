import { cropSource, type CropView } from './crop'

export type Picture = { source: Blob; url: string; width: number; height: number }

function readUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => (typeof reader.result === 'string' ? resolve(reader.result) : reject(new Error('unreadable')))
    reader.onerror = () => reject(new Error('unreadable'))
    reader.readAsDataURL(blob)
  })
}

export async function openPicture(source: Blob): Promise<Picture> {
  const [url, bitmap] = await Promise.all([readUrl(source), createImageBitmap(source)])
  const picture = { source, url, width: bitmap.width, height: bitmap.height }
  bitmap.close()
  return picture
}

export async function cropPicture(source: Blob, view: Omit<CropView, 'width' | 'height'>, edge: number): Promise<string> {
  const bitmap = await createImageBitmap(source)
  const { sx, sy, size } = cropSource({ ...view, width: bitmap.width, height: bitmap.height })
  const canvas = new OffscreenCanvas(edge, edge)
  const context = canvas.getContext('2d')
  if (!context) throw new Error('no canvas')
  context.drawImage(bitmap, sx, sy, size, size, 0, 0, edge, edge)
  bitmap.close()
  return readUrl(await canvas.convertToBlob({ type: 'image/jpeg', quality: 0.9 }))
}
