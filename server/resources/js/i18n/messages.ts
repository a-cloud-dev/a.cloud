import { de as germanBase } from './de/base'
import { de as germanAccount } from './de/account'
import { de as germanAdministration } from './de/administration'
import { de as germanDetails } from './de/details'
import { de as germanHome } from './de/home'
import { de as germanAssistant } from './de/assistant'
import { de as germanDrawings } from './de/drawings'
import { de as germanFinding } from './de/finding'
import { de as germanManagers } from './de/managers'
import { de as germanResults } from './de/results'
import { de as germanEngine } from './de/engine'
import { de as germanHealth } from './de/health'
import { de as germanPermissions } from './de/permissions'
import { de as germanRichtext } from './de/richtext'
import { de as germanStore } from './de/store'
import { de as germanTrail } from './de/trail'
import { de as germanTrouble } from './de/trouble'
import { en as englishBase } from './en/base'
import { en as englishAccount } from './en/account'
import { en as englishAdministration } from './en/administration'
import { en as englishDetails } from './en/details'
import { en as englishHome } from './en/home'
import { en as englishAssistant } from './en/assistant'
import { en as englishDrawings } from './en/drawings'
import { en as englishFinding } from './en/finding'
import { en as englishManagers } from './en/managers'
import { en as englishResults } from './en/results'
import { en as englishEngine } from './en/engine'
import { en as englishHealth } from './en/health'
import { en as englishPermissions } from './en/permissions'
import { en as englishRichtext } from './en/richtext'
import { en as englishStore } from './en/store'
import { en as englishTrail } from './en/trail'
import { en as englishTrouble } from './en/trouble'

const de = { ...germanBase, ...germanAccount, ...germanAdministration, ...germanDetails, ...germanHome, ...germanAssistant, ...germanDrawings, ...germanFinding, ...germanManagers, ...germanResults, ...germanEngine, ...germanHealth, ...germanPermissions, ...germanRichtext, ...germanStore, ...germanTrail, ...germanTrouble }
const en = { ...englishBase, ...englishAccount, ...englishAdministration, ...englishDetails, ...englishHome, ...englishAssistant, ...englishDrawings, ...englishFinding, ...englishManagers, ...englishResults, ...englishEngine, ...englishHealth, ...englishPermissions, ...englishRichtext, ...englishStore, ...englishTrail, ...englishTrouble }

export { de, en }
export type MessageKey = keyof typeof en
export type PluralKey = {
  [K in MessageKey]: K extends `${infer Base}.other` ? (`${Base}.one` extends MessageKey ? Base : never) : never
}[MessageKey]
