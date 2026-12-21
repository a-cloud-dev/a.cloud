import { existsSync, readFileSync } from 'node:fs'
import { EngineSession } from '../engine/session'
import { WorkerBackend, type WorkerLike } from '../engine/worker'

const GENERATED = 'resources/js/generated/editor/document'
const CORPUS = '../crates/office/tests/corpus/docx'

export const wasmBuilt = existsSync(`${GENERATED}/acloud_editor_wasm_bg.wasm`) && existsSync(`${CORPUS}/lo-report.docx`)

let ready: Promise<typeof import('@/generated/editor/document/acloud_editor_wasm.js')> | null = null

async function glue() {
  ready ??= import('@/generated/editor/document/acloud_editor_wasm.js').then((module) => {
    module.initSync({ module: readFileSync(`${GENERATED}/acloud_editor_wasm_bg.wasm`) })
    for (const face of ['LiberationSans-Regular', 'LiberationSerif-Regular', 'Carlito-Regular']) {
      const path = `public/engine-fonts/${face}.ttf`
      if (existsSync(path)) module.addFont(readFileSync(path))
    }
    return module
  })
  return ready
}

export async function corpusBytes(name: string): Promise<Uint8Array> {
  return readFileSync(`${CORPUS}/${name}`)
}

type Handler = (request: { id: number; method: string; args?: object }) => Promise<{ response: unknown; transfer: unknown[] }>

function inProcessWorker(handle: Handler): WorkerLike {
  const listeners: ((event: MessageEvent) => void)[] = []
  return {
    postMessage: (message) => {
      void handle(message).then(({ response }) => {
        for (const listener of listeners) listener(new MessageEvent('message', { data: response }))
      })
    },
    addEventListener: (_type, listener) => {
      listeners.push(listener)
    },
  }
}

export async function openCorpus(name = 'lo-report.docx'): Promise<EngineSession> {
  return openWordBytes(name, await corpusBytes(name))
}

export async function openWordBytes(name: string, bytes: Uint8Array): Promise<EngineSession> {
  const module = await glue()
  const { createHandler } = await import('@/generated/editor/document/worker-handler.js')
  const worker = new WorkerBackend(inProcessWorker(createHandler(module)))
  await worker.open('document', name, bytes)
  return EngineSession.fromBackend(worker.backend(), 'document')
}
