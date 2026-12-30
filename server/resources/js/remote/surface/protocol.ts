import { COPIED_CHARS, DATA_CHARS, toldKeys } from '@a-cloud/ui/contract'
import type { Json } from '@a-cloud/ui/protocol'
import * as v from 'valibot'
import { beginEntry } from '@a-cloud/ui/begin'
import type { SurfaceFont, SurfaceTheme } from '@/ui/dom/surfaceEnvironment'

export type SurfaceStart = { data: Json; files: string[]; theme: SurfaceTheme; fonts: SurfaceFont[]; shortcuts: string[]; coreKeys: string[]; fits?: boolean; stood?: Stood }

const json: v.GenericSchema<Json> = v.lazy(() => v.union([v.null(), v.boolean(), v.number(), v.string(), v.array(json), v.record(v.string(), json)]))
const bounded = v.pipe(json, v.check((value) => JSON.stringify(value).length <= DATA_CHARS, 'too much data'))
const name = v.pipe(v.string(), v.minLength(1), v.maxLength(200))
const id = v.pipe(v.number(), v.safeInteger())
const fontWeight = v.pipe(v.number(), v.safeInteger(), v.minValue(1), v.maxValue(1000))
const ADDRESS_CHARS = 2000
const MOST_ENTRIES = 50
const MOST_FIELDS = 24
const MOST_TABS = 8

const word = v.pipe(v.string(), v.maxLength(200))
const long = v.pipe(v.string(), v.maxLength(2000))
const key = v.pipe(v.string(), v.regex(/^[A-Za-z][A-Za-z0-9_]{0,39}$/))
const flag = v.optional(v.boolean())
const length = v.pipe(v.number(), v.safeInteger(), v.minValue(1), v.maxValue(10_000))
const coordinate = v.pipe(v.number(), v.finite())
const anchor = v.strictObject({ x: coordinate, y: coordinate, width: coordinate, height: coordinate })
const entry = v.strictObject({ id: name, label: word, icon: v.optional(word), danger: flag, checked: flag, disabled: flag, separator: flag, keys: v.optional(toldKeys), copy: v.optional(v.union([v.pipe(v.string(), v.maxLength(ADDRESS_CHARS)), v.strictObject({ text: v.pipe(v.string(), v.maxLength(COPIED_CHARS)) })])), to: v.optional(v.pipe(v.string(), v.maxLength(ADDRESS_CHARS))) })
const choice = v.union([word, v.number(), v.boolean()])
const when = v.optional(v.strictObject({ field: key, is: v.union([choice, v.pipe(v.array(choice), v.minLength(1), v.maxLength(200))]) }))
const field = v.pipe(
  v.strictObject({
    when,
    kind: v.picklist(['text', 'textarea', 'password', 'number', 'select', 'checkbox', 'date', 'time', 'colour']),
    label: word,
    value: v.optional(v.nullable(v.union([long, v.number(), v.boolean()]))),
    required: flag,
    maxLength: v.optional(length),
    options: v.optional(v.pipe(v.array(v.strictObject({ value: word, label: word })), v.minLength(1), v.maxLength(200))),
    suggestions: v.optional(v.pipe(v.array(word), v.maxLength(200))),
    unit: v.optional(v.pipe(v.string(), v.minLength(1), v.maxLength(12))),
    least: v.optional(coordinate),
    most: v.optional(coordinate),
    step: v.optional(v.pipe(coordinate, v.gtValue(0))),
    between: flag,
    example: v.optional(word),
    none: v.optional(word),
    answer: v.optional(v.undefined()),
  }),
  v.check(({ kind, value }) => kind !== 'password' || value === undefined, 'a password with a value'),
)
const fact = v.strictObject({ kind: v.literal('fact'), label: word, value: long, when })
const section = v.strictObject({ kind: v.literal('section'), title: word, fields: v.record(key, v.variant('kind', [field, fact])), when })
const countOf = (all: Record<string, v.InferOutput<typeof field> | v.InferOutput<typeof fact> | v.InferOutput<typeof section>>) => Object.values(all).reduce((count, part) => count + (part.kind === 'section' ? Object.keys(part.fields).length : 1), 0)
const fields = v.pipe(v.record(key, v.variant('kind', [field, fact, section])), v.check((all) => countOf(all) <= MOST_FIELDS, 'too many fields'))
const tabs = v.pipe(v.array(v.strictObject({ title: word, fields })), v.minLength(1), v.maxLength(MOST_TABS))
const menu = v.strictObject({ t: v.literal('menu'), id, clicked: v.boolean(), anchor, keyboard: v.boolean(), label: word, entries: v.pipe(v.array(v.union([beginEntry, entry])), v.minLength(1), v.maxLength(MOST_ENTRIES)) })
const emoji = v.strictObject({ t: v.literal('emoji'), id, clicked: v.boolean(), anchor, keyboard: v.boolean() })
const dialogHead = { t: v.literal('dialog'), id, clicked: v.boolean(), title: word, description: v.optional(long), confirm: v.optional(word), danger: flag, columns: v.optional(v.literal(2)), error: v.optional(long), errors: v.optional(v.record(key, word)) }
const dialog = v.union([v.strictObject({ ...dialogHead, fields, tabs: v.optional(v.undefined()) }), v.strictObject({ ...dialogHead, tabs, fields: v.optional(v.undefined()) })])

const MOST_PLACES = 20
const stood = v.pipe(v.record(v.pipe(v.string(), v.regex(/^[.\d]{0,300}$/)), v.tuple([coordinate, coordinate])), v.check((all) => Object.keys(all).length <= MOST_PLACES, 'too many places'))

export type Stood = v.InferOutput<typeof stood>
export type MenuAsked = v.InferOutput<typeof menu>
export type EmojiAsked = v.InferOutput<typeof emoji>
export type DialogAsked = v.InferOutput<typeof dialog>
export type FieldAsked = v.InferOutput<typeof field>
export type FactAsked = v.InferOutput<typeof fact>
export type FieldsAsked = v.InferOutput<typeof fields>

const message = v.variant('t', [
  menu,
  emoji,
  v.strictObject({ t: v.literal('started') }),
  v.strictObject({ t: v.literal('ready') }),
  v.strictObject({ t: v.literal('painted') }),
  v.strictObject({ t: v.literal('writing') }),
  v.strictObject({ t: v.literal('left') }),
  v.strictObject({ t: v.literal('stood'), stood }),
  v.strictObject({ t: v.literal('height'), height: v.pipe(v.number(), v.safeInteger(), v.minValue(0)) }),
  v.strictObject({ t: v.literal('scrolled'), away: v.boolean() }),
  v.strictObject({ t: v.literal('error'), message: v.pipe(v.string(), v.maxLength(2000)) }),
  v.strictObject({ t: v.literal('send'), type: name, data: bounded }),
  v.strictObject({ t: v.literal('shortcut'), key: name, meta: v.boolean(), ctrl: v.boolean() }),
  v.strictObject({ t: v.literal('coreKey'), key: v.pipe(v.string(), v.length(1)) }),
  v.strictObject({ t: v.literal('typed'), letter: v.pipe(v.string(), v.length(1)) }),
  v.strictObject({ t: v.literal('read'), id, name }),
  v.strictObject({ t: v.literal('preview'), id, name, size: v.pipe(v.number(), v.safeInteger(), v.minValue(1), v.maxValue(1024)) }),
  v.strictObject({ t: v.literal('fontList'), id }),
  v.strictObject({ t: v.literal('font'), id, family: name, weight: fontWeight, style: v.picklist(['normal', 'italic']), text: v.nullable(v.pipe(v.string(), v.maxLength(10_000))) }),
  v.strictObject({ t: v.literal('open'), id, address: v.pipe(v.string(), v.maxLength(ADDRESS_CHARS)) }),
  v.strictObject({ t: v.literal('download'), id, name, blob: v.optional(v.instance(Blob)) }),
  v.strictObject({ t: v.literal('upload'), id, name, blob: v.instance(Blob) }),
  v.strictObject({ t: v.literal('live'), id, op: v.picklist(['join', 'send', 'last', 'presence', 'signal', 'snapshot', 'leave']), kind: name, room: name, data: v.unknown() }),
  v.strictObject({ t: v.literal('store'), id, op: v.picklist(['get', 'keys', 'change', 'clear', 'lock', 'unlock', 'beforeSignOut']), data: v.unknown() }),
])

export const frameMessage = v.union([message, dialog])

export type FrameMessage = v.InferOutput<typeof frameMessage>
