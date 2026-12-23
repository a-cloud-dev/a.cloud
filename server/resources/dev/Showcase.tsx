import { Actions } from './kit/Actions'
import { Choices } from './kit/Choices'
import { Display } from './kit/Display'
import { Feedback } from './kit/Feedback'
import { Inputs } from './kit/Inputs'
import { Navigation } from './kit/Navigation'
import { Overlays } from './kit/Overlays'

export function Showcase({ touch }: { touch: boolean }) {
  return (
    <main data-touch={touch} className="mx-auto grid max-w-7xl gap-10 bg-background p-6 text-foreground">
      <Actions />
      <Inputs />
      <Choices />
      <Display />
      <Navigation />
      <Feedback />
      <Overlays />
    </main>
  )
}
