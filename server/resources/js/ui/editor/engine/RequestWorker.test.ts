import { describe, expect, it, vi } from 'vitest'
import { RequestWorker } from './RequestWorker'

class TestPort extends EventTarget {
  readonly postMessage = vi.fn()
  readonly terminate = vi.fn()
  reply(data: unknown) {
    this.dispatchEvent(new MessageEvent('message', { data }))
  }
}

describe('editor worker requests', () => {
  it('associates concurrent binary replies to the exact request id', async () => {
    const transport = new TestPort()
    const worker = new RequestWorker(transport)
    const input = new Uint8Array([5, 6]).buffer
    const a = worker.request({ op: 'open', bytes: input }, [input])
    const b = worker.request({ op: 'snapshot' })
    expect(transport.postMessage).toHaveBeenNthCalledWith(1, { id: 1, op: 'open', bytes: input }, [input])
    transport.reply({ id: 91, ok: true, result: 'unrelated' })
    transport.reply({ id: 2, ok: true, result: 'model' })
    transport.reply({ id: 1, ok: true, result: input })
    await expect(a).resolves.toEqual(input)
    await expect(b).resolves.toBe('model')
    worker.stop()
    expect(transport.terminate).toHaveBeenCalledOnce()
  })

  it('rejects all outstanding work on a transport failure and does not reopen', async () => {
    const transport = new TestPort()
    const worker = new RequestWorker(transport)
    const request = worker.request({ op: 'render' })
    transport.dispatchEvent(new Event('error'))
    await expect(request).rejects.toThrow('disconnected')
    await expect(worker.request({ op: 'save' })).rejects.toThrow('disconnected')
    expect(transport.terminate).toHaveBeenCalledOnce()
  })
})
