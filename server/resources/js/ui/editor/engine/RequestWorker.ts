import { later } from '@/ui/timers'

type Waiter = {
  settle: (ok: boolean, value: unknown) => void
  cancel: () => void
}

export type EditorWorkerPort = Pick<Worker, 'postMessage' | 'terminate' | 'addEventListener' | 'removeEventListener'>

const MAX_PENDING = 32
const REQUEST_TIMEOUT = 30_000

export class RequestWorker {
  private sequence = 0
  private closed = false
  private pending = new Map<number, Waiter>()

  constructor(private readonly worker: EditorWorkerPort) {
    worker.addEventListener('message', this.receive)
    worker.addEventListener('error', this.failed)
    worker.addEventListener('messageerror', this.failed)
  }

  private receive = (event: Event) => {
    if (!(event instanceof MessageEvent)) return
    const reply: unknown = event.data
    if (typeof reply !== 'object' || reply === null || !('id' in reply) || typeof reply.id !== 'number' || !('ok' in reply) || typeof reply.ok !== 'boolean') return
    const pending = this.pending.get(reply.id)
    if (!pending) return
    this.pending.delete(reply.id)
    pending.cancel()
    if (reply.ok) pending.settle(true, 'result' in reply ? reply.result : undefined)
    else pending.settle(false, new Error('error' in reply && typeof reply.error === 'string' ? reply.error.slice(0, 300) : 'Editor command failed'))
  }

  private failed = () => this.stop(new Error('Editor worker disconnected'))

  request(message: object, transfer: Transferable[] = []): Promise<unknown> {
    if (this.closed) return Promise.reject(new Error('Editor worker disconnected'))
    if (this.pending.size >= MAX_PENDING) return Promise.reject(new Error('Editor worker is busy'))
    const id = ++this.sequence
    return new Promise<unknown>((resolve, reject) => {
      const cancel = later(() => this.stop(new Error('Editor worker did not answer')), REQUEST_TIMEOUT)
      this.pending.set(id, { settle: (ok, result) => { if (ok) resolve(result); else reject(result) }, cancel })
      try { this.worker.postMessage({ ...message, id }, transfer) } catch (error) {
        this.pending.delete(id)
        cancel()
        reject(error)
      }
    })
  }

  stop(cause: Error = new Error('Editor worker closed')): void {
    if (this.closed) return
    this.closed = true
    this.worker.removeEventListener('message', this.receive)
    this.worker.removeEventListener('error', this.failed)
    this.worker.removeEventListener('messageerror', this.failed)
    this.worker.terminate()
    for (const waiter of this.pending.values()) {
      waiter.cancel()
      waiter.settle(false, cause)
    }
    this.pending.clear()
  }
}
