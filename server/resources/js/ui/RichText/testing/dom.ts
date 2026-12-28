import { Window } from 'happy-dom'

const browser = new Window({ url: 'http://localhost/', settings: { disableCSSFileLoading: true, disableJavaScriptFileLoading: true } })

const NAMES = ['document', 'Document', 'navigator', 'localStorage', 'Node', 'Element', 'HTMLElement', 'HTMLInputElement', 'HTMLTextAreaElement', 'HTMLImageElement', 'HTMLAnchorElement', 'DOMParser', 'MutationObserver', 'ResizeObserver', 'Event', 'MouseEvent', 'KeyboardEvent', 'ClipboardEvent', 'DataTransfer', 'File', 'FileList', 'getSelection', 'getComputedStyle', 'matchMedia', 'requestAnimationFrame', 'cancelAnimationFrame', 'CSSStyleSheet', 'ShadowRoot', 'DocumentFragment'] as const

for (const name of NAMES) {
  const found: unknown = Reflect.get(browser, name)
  const bound = typeof found === 'function' && /^[a-z]/.test(name) ? found.bind(browser) : found
  Object.defineProperty(globalThis, name, { value: bound, configurable: true, writable: true })
}
Object.defineProperty(globalThis, 'window', { value: browser, configurable: true, writable: true })
Object.defineProperty(globalThis, 'IS_REACT_ACT_ENVIRONMENT', { value: true, configurable: true })
Object.defineProperty(globalThis, 'createImageBitmap', { value: async () => ({ width: 40, height: 30 }), configurable: true, writable: true })
