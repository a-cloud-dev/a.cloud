type Turned = Pick<WheelEvent, 'deltaX' | 'deltaY' | 'deltaMode' | 'timeStamp'>

type Rolled = { sum: number; at: number; isSpent: boolean }

const LINE_PX = 34
const QUIET_MS = 250
const TURN_PX = 100
const ZOOM_PX = 40
const NOTHING: Rolled = { sum: 0, at: Number.NEGATIVE_INFINITY, isSpent: false }

const pixels = ({ deltaY, deltaMode }: Turned) => (deltaMode === 0 ? deltaY : deltaY * LINE_PX)

export function pageTurner(): (event: Turned, isScrolling?: boolean) => 1 | -1 | null {
  let rolled = NOTHING
  return (event, isScrolling = false) => {
    const before = event.timeStamp - rolled.at > QUIET_MS ? NOTHING : rolled
    const isUpright = Math.abs(event.deltaY) > 2 * Math.abs(event.deltaX)
    const sum = before.sum + (isUpright ? pixels(event) : 0)
    const isTurn = !before.isSpent && !isScrolling && Math.abs(sum) >= TURN_PX
    rolled = { sum, at: event.timeStamp, isSpent: before.isSpent || isTurn || isScrolling }
    if (!isTurn) return null
    return sum > 0 ? 1 : -1
  }
}

export function zoomer(): (event: Turned) => 1 | -1 | null {
  let rolled = NOTHING
  return (event) => {
    const before = event.timeStamp - rolled.at > QUIET_MS ? 0 : rolled.sum
    const sum = before + pixels(event)
    const isStep = Math.abs(sum) >= ZOOM_PX
    rolled = { sum: isStep ? 0 : sum, at: event.timeStamp, isSpent: false }
    if (!isStep) return null
    return sum > 0 ? -1 : 1
  }
}
