import { forwardRef, type ButtonHTMLAttributes } from 'react'
import { ChevronDownIcon } from 'lucide-react'
import { Button } from './Button'
import { Icon } from './Icon'

export const MenuArrow = ({ quiet = false }: { quiet?: boolean }) => <Icon icon={ChevronDownIcon} size={14} className={quiet ? 'text-subtle' : undefined} />

export const MenuButton = forwardRef<HTMLButtonElement, ButtonHTMLAttributes<HTMLButtonElement>>(function MenuButton({ children, ...rest }, ref) {
  return (
    <Button ref={ref} variant="outlined" {...rest}>
      {children}
      <MenuArrow quiet />
    </Button>
  )
})
