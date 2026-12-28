import { useLayoutEffect, type ComponentProps, type RefObject } from 'react'
import { scrollerOf } from './dom/showPlace'
import { Row } from './Stack'

type Props = Omit<ComponentProps<typeof Row>, 'ref' | 'stays'> & { ref: RefObject<HTMLDivElement | null> }

export function StayingRow({ ref, ...props }: Props) {
  useLayoutEffect(() => {
    const row = ref.current
    const scroller = row && scrollerOf(row)
    if (!scroller) return
    const place = () => {
      row.style.top = `-${getComputedStyle(scroller).paddingTop || '0px'}`
    }
    const sizes = new ResizeObserver(place)
    sizes.observe(scroller)
    place()
    return () => sizes.disconnect()
  }, [ref])
  return <Row ref={ref} {...props} stays />
}
