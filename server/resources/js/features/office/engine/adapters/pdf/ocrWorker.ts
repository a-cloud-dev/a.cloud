import { PDF_OCR_ASSETS } from '@/http/pdfOcrAssets'
import { makeWord, type OcrLanguage } from './ocr'

export const ocrAssetsInstalled = Object.keys(import.meta.glob('@/generated/pdf-ocr/ready.json')).length > 0

export async function recognizePdf(png: string, width: number, height: number, languages: OcrLanguage[], progress: (fraction: number) => void) {
  const { createWorker, OEM } = await import('tesseract.js')
  let reject: (error: Error) => void = () => undefined
  const failure = new Promise<never>((_resolve, fail) => { reject = fail })
  const worker = await Promise.race([failure, createWorker(languages, OEM.LSTM_ONLY, {
    workerPath: `${PDF_OCR_ASSETS}/worker.min.js`,
    corePath: `${PDF_OCR_ASSETS}/tesseract-core-lstm.wasm.js`,
    langPath: PDF_OCR_ASSETS,
    workerBlobURL: false,
    cacheMethod: 'none',
    gzip: true,
    logger: (event) => {
      if (event.status === 'recognizing text') progress(event.progress)
    },
    errorHandler: (error) => reject(new Error(String(error))),
  })])
  try {
    const { data } = await worker.recognize(`data:image/png;base64,${png}`, {}, { blocks: true, text: false })
    return (data.blocks ?? []).flatMap((block) => block.paragraphs.flatMap((paragraph) => paragraph.lines.flatMap((line) => line.words.flatMap((word) => {
      const { x0, y0, x1, y1 } = word.bbox
      const recognized = makeWord(word.text, [x0, y0, x1, y1], width, height)
      return recognized ? [recognized] : []
    }))))
  } finally {
    await worker.terminate()
  }
}
