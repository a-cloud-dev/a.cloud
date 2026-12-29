import { after, atOnce, saidKey, saidOf, type Usage } from './database.ts'
import { standing, stillOurs } from './opening.ts'
import type { Place } from './sealing.ts'

export type Sentence = { app: string; sentence: string }

export async function keepSentence(place: Place, sentence: string | null): Promise<null> {
  const written = await atOnce(['stores', 'about'], 'readwrite', (part) => {
    if (sentence === null) part('about').delete(saidKey(place))
    else part('about').put(sentence, saidKey(place))
    return standing(part, place)
  })
  if (written.kept.result?.epoch !== place.epoch) await atOnce(['about'], 'readwrite', (part) => part('about').delete(saidKey(place)))
  stillOurs(written, place)
  return null
}

export async function sentencesOf(person: number): Promise<Sentence[]> {
  const read = await atOnce(['usage', 'about'], 'readonly', (part) => ({
    used: part('usage').getAll(after([person])),
    stores: part('usage').getAllKeys(after([person])),
    said: part('about').getAll(saidOf(person)),
    saidIn: part('about').getAllKeys(saidOf(person)),
  }))
  const usages: Usage[] = read.used.result
  const holding = new Set(read.stores.result.filter((_, index) => (usages[index]?.count ?? 0) > 0).map(String))
  return read.saidIn.result.flatMap((key, index) => {
    if (!Array.isArray(key)) return []
    const [, , app, epoch] = key
    return holding.has(String([person, app, epoch])) ? [{ app: String(app), sentence: String(read.said.result[index]) }] : []
  })
}
