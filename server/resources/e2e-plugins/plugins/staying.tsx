import { Page, Surface } from '@a-cloud/ui'

export function Staying() {
  return (
    <Page title="Staying" unsaved>
      <Surface name="letter" label="Letter" height={300} data={{ quiet: true }} />
    </Page>
  )
}
