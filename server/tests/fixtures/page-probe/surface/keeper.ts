import type { SurfaceArea } from '@a-cloud/ui/surface'

const NAME = 'line/first'
const LOST = 'The line you kept here is lost.'

const reasonOf = (cause: unknown): string => (typeof cause === 'object' && cause !== null && 'code' in cause ? String(cause.code) : String(cause))

export default async function draw({ store }: SurfaceArea): Promise<void> {
  const field = document.createElement('input')
  field.ariaLabel = 'Line'
  const button = document.createElement('button')
  button.textContent = 'Keep'
  const said = document.createElement('output')
  document.body.append(field, button, said)

  const tell = async (work: () => Promise<string>): Promise<void> => {
    said.textContent = await work().catch(reasonOf)
  }

  button.addEventListener('click', () =>
    void tell(async () => {
      await store.change({ put: { [NAME]: new TextEncoder().encode(field.value) } })
      await store.beforeSignOut(LOST)
      return `kept ${field.value}`
    }),
  )
  await tell(async () => {
    const [kept] = await store.get([NAME])
    return kept ? `found ${new TextDecoder().decode(kept)}` : 'nothing yet'
  })
}
