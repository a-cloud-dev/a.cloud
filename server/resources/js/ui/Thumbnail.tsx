import type { ImgHTMLAttributes } from 'react'
import { cn } from './shadcn/utils'

interface Props extends ImgHTMLAttributes<HTMLImageElement> {
  mime?: string
}

function beginsAtTheTop(mime?: string): boolean {
  return mime !== undefined && !/^(image|video)\//.test(mime)
}

export function Thumbnail({ className, mime, alt = '', ...props }: Props) {
  return <img data-slot="thumbnail" alt={alt} className={cn('block size-full object-cover ring-1 ring-inset ring-border dark:brightness-80', beginsAtTheTop(mime) && 'object-top', className)} {...props} />
}
