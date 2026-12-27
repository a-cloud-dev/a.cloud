import { isField } from './writing'

let isUnderWay = false

document.addEventListener('keydown', ({ key, target }) => void (isUnderWay = key.startsWith('Arrow') || (isField(target) && key !== 'Enter')), true)
document.addEventListener('pointerdown', () => void (isUnderWay = false), true)

export const openedByPress = (): boolean => navigator.userActivation?.isActive === true && !isUnderWay
