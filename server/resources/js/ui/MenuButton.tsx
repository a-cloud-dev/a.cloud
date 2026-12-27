import { forwardRef, type ButtonHTMLAttributes } from 'react'
import { ChevronDownIcon } from 'lucide-react'
import { Button } from './Button'
import { Icon } from './Icon'

export const MenuButton = forwardRef<HTMLButtonElement, ButtonHTMLAttributes<HTMLButtonElement>>(function MenuButton({ children, ...rest }, ref) {
  return (
    <Button ref={ref} variant="outlined" {...rest}>
      {children}
      <Icon icon={ChevronDownIcon} size={14} className="text-subtle" />
    </Button>
  )
})
