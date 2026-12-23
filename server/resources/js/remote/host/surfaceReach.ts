import { focusFrame, openOutside, saveToDevice, wasClickedIn } from '@/ui/hooks/frameReach'

type Reached = { frame: () => HTMLIFrameElement | null; focused: () => void; fileUrl: (name: string) => string }

export function surfaceReach({ frame, focused, fileUrl }: Reached) {
  const clicked = () => {
    const shown = frame()
    if (!shown || !wasClickedIn(shown)) throw new Error('only right after a click or key press in the surface')
  }
  return {
    focus: () => {
      const shown = frame()
      if (shown) focusFrame(shown, focused)
    },
    open: async (address: string) => {
      clicked()
      openOutside(address)
    },
    download: async (name: string) => {
      const url = fileUrl(name)
      clicked()
      saveToDevice(url)
    },
  }
}
