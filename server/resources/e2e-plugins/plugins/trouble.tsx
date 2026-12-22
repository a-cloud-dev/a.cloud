import { createElement } from 'react'
import { Button, definePlugin, Dialog, Page, useVisit } from '@a-cloud/ui'

function Buttons({ kind }: { kind: string }) {
  const visit = useVisit()
  const run = {
    loop: () => {
      for (;;) continue
    },
    memory: () => {
      const hoard: Uint8Array[] = []
      for (;;) if (hoard.length < 64) hoard.push(new Uint8Array(8 * 1024 * 1024).fill(1))
    },
    visits: () => {
      for (let index = 0; index < 1000; index++) void visit('post', '/spam', { index })
    },
    escape: () => void visit('post', '/../../settings', {}),
  }[kind]
  return (
    <Page title="Trouble">
      <Button onPress={() => run?.()}>Start</Button>
    </Page>
  )
}

const Unknown = () => <Page title="Unknown">{createElement('iframe', { src: 'https://example.com' })}</Page>

const Trap = () => (
  <Page title="Trap">
    <Dialog title="You cannot leave" open onClose={() => undefined}>
      <Button>Stay</Button>
    </Dialog>
  </Page>
)

function Noise() {
  return (
    <Page title="Noise">
      <Button
        onPress={() =>
          setInterval(() => {
            for (let index = 0; index < 5000; index++) self.postMessage(index)
          }, 0)
        }
      >
        Start
      </Button>
    </Page>
  )
}

definePlugin({ views: { Buttons, Unknown, Trap, Noise } })
