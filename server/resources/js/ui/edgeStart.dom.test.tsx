import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, test } from 'vitest'
import { PlusIcon } from 'lucide-react'
import { Button, IconButton } from './Button'
import { Row, Stack } from './Stack'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

afterEach(() => document.body.replaceChildren())

async function edges(tree: React.ReactNode) {
  const container = document.body.appendChild(document.createElement('div'))
  const root = createRoot(container)
  await act(async () => root.render(tree))
  const buttons = [...container.querySelectorAll('button')]
  const found = buttons.map((button) => button.getAttribute('data-edge'))
  const box = buttons[0]?.parentElement?.className ?? ''
  act(() => root.unmount())
  return { found, box }
}

describe('a button without a frame at the start of a line', () => {
  test('says how far its words stand in, so they keep the edge of the text above', async () => {
    const { found, box } = await edges(
      <Stack>
        <Button variant="text">Reply</Button>
        <Button variant="text" compact>Show earlier</Button>
        <IconButton icon={PlusIcon} label="Label" tip={false} />
        <IconButton icon={PlusIcon} label="Label" tip={false} small />
        <Button variant="outlined">Framed</Button>
        <Button variant="filled">Filled</Button>
      </Stack>,
    )
    expect(found).toEqual(['text', 'compact', 'icon', 'small-icon', null, null])
    expect(box).toContain('[&>[data-edge=text]]:-ml-3')
    expect(box).toContain('[&>[data-edge=compact]]:-ml-2')
  })

  test('moves in a line only when it stands first', async () => {
    const { box } = await edges(
      <Row>
        <Button variant="text">To me</Button>
      </Row>,
    )
    expect(box).toContain('[&>[data-edge=text]:first-child]:-ml-3')
    expect(box).not.toContain('[&>[data-edge=text]]:-ml-3')
  })

  test('stays where it is in a line that does not start at the edge', async () => {
    const { box } = await edges(
      <Row align="end">
        <Button variant="text">Cancel</Button>
      </Row>,
    )
    expect(box).not.toContain('data-edge')
  })
})
