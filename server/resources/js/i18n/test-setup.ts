import { loadAdministration, loadTrouble } from './index'

await Promise.all([loadTrouble('en'), loadTrouble('de'), loadAdministration('en'), loadAdministration('de')])
