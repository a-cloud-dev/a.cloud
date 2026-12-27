import { focusFrame, offerFocus, openOutside, saveBytes, saveToDevice, wasClickedIn, whenClickedIn } from '@/ui/dom/frameReach'

type Reached = { frame: () => HTMLIFrameElement | null; focused: () => void; fileUrl: (name: string) => string }

export function surfaceReach({ frame, focused, fileUrl }: Reached) {
  const clicked = () => {
    const shown = frame()
    if (!shown || !wasClickedIn(shown)) throw new Error('only right after a click or key press in the surface')
  }
  return {
    clickArrived: async () => {
      const shown = frame()
      if (!shown || !(await whenClickedIn(shown))) throw new Error('only right after a click or key press in the surface')
    },
    focus: () => {
      const shown = frame()
      if (shown) focusFrame(shown, focused)
    },
    offer: () => {
      const shown = frame()
      if (shown) offerFocus(shown, focused)
    },
    open: async (address: string) => {
      clicked()
      openOutside(address)
    },
    download: async (name: string, blob?: Blob) => {
      const url = blob ? null : fileUrl(name)
      clicked()
      if (blob) saveBytes(blob, name)
      else if (url !== null) saveToDevice(url)
    },
  }
}
