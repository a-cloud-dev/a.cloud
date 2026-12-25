export class FakeSource {
  static CLOSED = 2
  static opened: FakeSource[] = []
  readyState = 1
  isClosed = false
  onmessage: ((event: { data: string }) => void) | null = null
  onerror: (() => void) | null = null
  constructor(readonly url: string) {
    FakeSource.opened.push(this)
  }
  close() {
    this.isClosed = true
  }
  say(only: string[]) {
    this.hear({ only })
  }
  hear(message: unknown) {
    this.onmessage?.({ data: JSON.stringify(message) })
  }
  private named = new Map<string, (event: { data: string }) => void>()
  addEventListener(name: string, listener: (event: { data: string }) => void) {
    this.named.set(name, listener)
  }
  hello(name: string) {
    this.named.get('hello')?.({ data: name })
  }
  pause(url: string, isBusy = false) {
    this.named.get('later')?.({ data: JSON.stringify({ url, isBusy }) })
  }
  refuse() {
    this.readyState = FakeSource.CLOSED
    this.onerror?.()
  }
}
