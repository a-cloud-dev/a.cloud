import { BEGIN_LIMITS, type BeginValues, type BegunFile, type BegunMessage } from '@a-cloud/ui/begin'
import type { BeginOffer, BeginTakes } from '@/types/api'
import { lineOf, textOf } from './words'

type Given = NonNullable<BeginValues[string]>
type Value = BegunMessage['values'][string]
type TooMuch = 'people' | 'files' | 'size'
type Fitted = { values: BegunMessage['values']; field?: string; nodes: number[] }

const isLink = (given: Given): given is { title: string; to: string } => typeof given === 'object' && 'to' in given
const isMoment = (given: Given): given is { at: string; zone: string } | { day: string } => typeof given === 'object' && ('at' in given || 'day' in given)

export const nodesOf = (given: Given | undefined): number[] =>
  Array.isArray(given) ? given.flatMap((one) => (typeof one === 'object' ? [Number(one.node)] : [])) : []

const PERSON = /^(\d{1,19}|[^\s@<>"(),:;[\]\\]+@[^\s@<>"(),:;[\]\\]+)$/u

const peopleOf = (given: Given): string[] | undefined => {
  if (!Array.isArray(given) || given.length === 0) return undefined
  const people = given.flatMap((one) => (typeof one === 'string' ? [lineOf(one, BEGIN_LIMITS.line)] : []))
  const known = [...new Set(people.filter((one) => PERSON.test(one)))]
  return people.length === given.length && known.length > 0 ? known : undefined
}

function valueOf(type: BeginTakes, given: Given, link: (to: string) => string | null): Value | undefined {
  if (type === 'line' || type === 'text') {
    if (typeof given !== 'string') return undefined
    return (type === 'line' ? lineOf(given, BEGIN_LIMITS.line) : textOf(given, BEGIN_LIMITS.text)) || undefined
  }
  if (type === 'people') return peopleOf(given)
  if (type === 'moment') return isMoment(given) ? given : undefined
  if (type !== 'link' || !isLink(given) || given.to.length > BEGIN_LIMITS.address) return undefined
  const to = link(given.to)
  return to === null ? undefined : { title: lineOf(given.title, BEGIN_LIMITS.line), to }
}

const isFile = (type: BeginTakes | undefined): boolean => type === 'files' || type === 'copies'

export const takesFiles = (offer: BeginOffer): boolean => Object.values(offer.takes).some(isFile)

const isFor = (type: BeginTakes, given: Given | undefined): boolean => given !== undefined && (isFile(type) ? nodesOf(given).length > 0 : valueOf(type, given, (to) => to) !== undefined)

export const meetsNeeds = ({ takes, needs }: BeginOffer, values: BeginValues): boolean =>
  needs.every((name) => {
    const type = takes[name]
    return type !== undefined && isFor(type, values[name])
  })

export const takesAny = ({ takes }: BeginOffer, values: BeginValues): boolean => Object.entries(takes).some(([name, type]) => type !== undefined && isFor(type, values[name]))

export function fitted({ takes }: BeginOffer, given: BeginValues, link: (to: string) => string | null): Fitted | { tooMuch: TooMuch } {
  const values: BegunMessage['values'] = {}
  let nodes: number[] = []
  let field: string | undefined
  for (const [name, type] of Object.entries(takes).slice(0, BEGIN_LIMITS.fields)) {
    const one = given[name]
    if (type === undefined || one === undefined) continue
    if (isFile(type)) {
      nodes = [...new Set(nodesOf(one))]
      field = name
      continue
    }
    const value = valueOf(type, one, link)
    if (Array.isArray(value) && value.length > BEGIN_LIMITS.people) return { tooMuch: 'people' }
    if (value !== undefined) values[name] = value
  }
  if (nodes.length > BEGIN_LIMITS.files) return { tooMuch: 'files' }
  if (new TextEncoder().encode(JSON.stringify(values)).length > BEGIN_LIMITS.bytes) return { tooMuch: 'size' }
  return { values, field, nodes }
}

export const refOf = (index: number): string => `begun-${index + 1}-${crypto.randomUUID()}`

export const shownFile = (id: string, { name, size, mime }: { name: string; size: number; mime: string }): BegunFile => ({ id, name: lineOf(name, BEGIN_LIMITS.line), size, type: mime })
