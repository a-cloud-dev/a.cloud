import * as v from 'valibot'
import { DEVICE_MESSAGE_BYTES, DEVICE_NAME_CHARS, DEVICE_SENTENCE_CHARS, DEVICE_STORE_VALUES, DEVICE_VALUE_BYTES } from '../../limits.ts'
import { StoreRefused } from './refused.ts'

const name = v.pipe(
  v.string('a name is a text'),
  v.minLength(1, 'a name is empty'),
  v.maxLength(DEVICE_NAME_CHARS, `a name has more than ${DEVICE_NAME_CHARS} characters`),
  v.check((text) => !/\p{Surrogate}/u.test(text), 'a name holds half a character'),
)
const names = v.pipe(v.array(name, 'names are a list'), v.maxLength(DEVICE_STORE_VALUES, 'too many names'))
const prefix = v.union([v.literal(''), name])
const NOT_PLAIN = /[\p{Cc}\p{Zl}\p{Zp}\p{Surrogate}\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069]/u
const sentence = v.nullable(
  v.pipe(
    v.string('a sentence is a text'),
    v.check((text) => text.trim() !== '', 'a sentence is empty'),
    v.maxLength(DEVICE_SENTENCE_CHARS, `a sentence has more than ${DEVICE_SENTENCE_CHARS} characters`),
    v.check((text) => !NOT_PLAIN.test(text), 'a sentence is one line of plain text'),
  ),
)
const change = v.strictObject({
  put: v.pipe(v.array(v.tuple([name, v.instance(Uint8Array, 'a value is bytes')])), v.maxLength(DEVICE_STORE_VALUES, 'too many values')),
  delete: names,
})

export type Change = v.InferOutput<typeof change>

function read<Schema extends v.GenericSchema>(schema: Schema, data: unknown): v.InferOutput<Schema> {
  const parsed = v.safeParse(schema, data)
  if (parsed.success) return parsed.output
  throw new StoreRefused('invalid', parsed.issues[0].message)
}

export const askedName = (data: unknown): string => read(name, data)
export const askedNames = (data: unknown): string[] => [...new Set(read(names, data))]
export const askedPrefix = (data: unknown): string => read(prefix, data)
export const askedSentence = (data: unknown): string | null => read(sentence, data)

export function askedChange(data: unknown): Change {
  const asked = read(change, data)
  const touched = [...asked.put.map(([one]) => one), ...asked.delete]
  if (new Set(touched).size !== touched.length) throw new StoreRefused('invalid', 'a name is changed twice')
  if (asked.put.some(([, bytes]) => bytes.byteLength > DEVICE_VALUE_BYTES)) throw new StoreRefused('too-large', `a value has more than ${DEVICE_VALUE_BYTES} bytes`)
  const sent = asked.put.reduce((sum, [, bytes]) => sum + bytes.byteLength, 0)
  if (sent > DEVICE_MESSAGE_BYTES) throw new StoreRefused('too-large', `a change has more than ${DEVICE_MESSAGE_BYTES} bytes`)
  return asked
}
