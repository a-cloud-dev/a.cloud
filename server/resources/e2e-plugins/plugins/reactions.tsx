import { Page, Reactions, Text, useState } from '@a-cloud/ui'

type Given = { sign: string; count: number; mine: boolean; people: string[] }

const ME = 'Anna Weber'
const FIRST: Given[] = [
  { sign: '👍', count: 2, mine: false, people: ['Pia Nord', 'Lea Nordmann'] },
  { sign: '🎉', count: 1, mine: true, people: [ME] },
]

function changed(all: Given[], sign: string, given: boolean): Given[] {
  const old = all.find((one) => one.sign === sign) ?? { sign, count: 0, mine: false, people: [] }
  const now = { sign, count: old.count + (given ? 1 : -1), mine: given, people: given ? [...old.people, ME] : old.people.filter((name) => name !== ME) }
  const rest = all.includes(old) ? all.map((one) => (one === old ? now : one)) : [...all, now]
  return rest.filter((one) => one.count > 0)
}

export function Answered() {
  const [given, setGiven] = useState(FIRST)
  return (
    <Page title="Notice">
      <Text>The north quay is closed until Friday.</Text>
      <Reactions given={given} onReact={({ sign, given: wanted }) => setGiven(changed(given, sign, wanted))} />
    </Page>
  )
}
