export async function noLargerThan(picture: Blob, size: number): Promise<Blob> {
  const drawn = await createImageBitmap(picture)
  try {
    const ratio = size / Math.max(drawn.width, drawn.height)
    if (ratio >= 1) return picture
    const canvas = new OffscreenCanvas(Math.max(1, Math.round(drawn.width * ratio)), Math.max(1, Math.round(drawn.height * ratio)))
    canvas.getContext('2d')?.drawImage(drawn, 0, 0, canvas.width, canvas.height)
    return await canvas.convertToBlob({ type: 'image/png' })
  } finally {
    drawn.close()
  }
}
