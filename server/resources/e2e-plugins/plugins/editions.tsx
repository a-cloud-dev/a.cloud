import { useState } from 'react'
import { Button, definePlugin, Page, Surface, Text } from '@a-cloud/ui'

function Notes() {
  const [isOpen, setOpen] = useState(false)
  const [isKept, setKept] = useState(false)
  return (
    <Page title="Harbour log" unsaved={!isKept}>
      <Text>Edition edition-name</Text>
      <Button onPress={() => setOpen(true)}>Open the second sheet</Button>
      <Button onPress={() => setKept(true)}>Keep the log</Button>
      <Surface name="first" label="First sheet" height={160} />
      {isOpen ? <Surface name="second" label="Second sheet" height={160} /> : null}
    </Page>
  )
}

definePlugin({ views: { Notes } })
