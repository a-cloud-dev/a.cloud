import { loadAdministration } from './index'

await Promise.all([loadAdministration('en'), loadAdministration('de')])
