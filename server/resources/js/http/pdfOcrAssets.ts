export const PDF_OCR_ASSETS = '/ocr/pdf/6.0.1'

export async function havePdfOcrAssets(signal: AbortSignal) {
  try {
    const names = ['worker.min.js', 'tesseract-core-lstm.wasm.js', 'tesseract-core-lstm.wasm', 'eng.traineddata.gz', 'deu.traineddata.gz']
    const results = await Promise.all(names.map(async (name) => {
      const response = await fetch(`${PDF_OCR_ASSETS}/${name}`, { method: 'HEAD', mode: 'same-origin', redirect: 'error', signal })
      return response.ok && !response.headers.get('content-type')?.includes('text/html')
    }))
    return results.every(Boolean)
  } catch {
    return false
  }
}
