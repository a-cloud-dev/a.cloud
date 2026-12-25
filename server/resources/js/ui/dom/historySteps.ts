import * as v from 'valibot'

const entry = v.object({ index: v.number() })
const moved = v.object({ from: entry })
const watched = v.object({ currentEntry: entry })
const BACK = -1

let step = BACK

export const lastStep = (): number => step || BACK

export function watchSteps(): void {
  const navigation: unknown = Reflect.get(window, 'navigation')
  if (!(navigation instanceof EventTarget)) return
  navigation.addEventListener('currententrychange', (event) => {
    const [before, now] = [v.safeParse(moved, event), v.safeParse(watched, navigation)]
    step = before.success && now.success ? now.output.currentEntry.index - before.output.from.index : BACK
  })
}
