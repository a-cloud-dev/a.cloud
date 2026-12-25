import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test } from 'vitest'
import { People } from './People'

test('several windows of one person are one face, and the own windows are none', () => {
  const seat = (member: string, person: string, name: string) => ({ member, person, name, state: null })
  const members = [seat('a', '1', 'Ada Winter'), seat('b', '1', 'Ada Winter'), seat('c', '2', 'Ben Sommer'), seat('d', '2', 'Ben Sommer')]

  const html = renderToStaticMarkup(<People members={members} self="a" />)

  expect(html.match(/Ben Sommer/g)?.length).toBe(renderToStaticMarkup(<People members={[members[0], members[2]].flatMap((one) => one ?? [])} self="a" />).match(/Ben Sommer/g)?.length)
  expect(html).not.toContain('Ada Winter')
})
