import { ArrowLeftIcon } from 'lucide-react'
import { IconButton } from '@/ui/Button'
import { BarRow } from '@/ui/fileBar/BarRow'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { useAppBar } from '@/ui/hooks/appBar'

export function TestBar() {
  const { page } = useAppBar()
  const phone = useIsPhone()
  if (!page) return null
  return (
    <BarRow
      of="page"
      target={page}
      start={page.start}
      end={page.end}
      content=""
      more="More"
      phone={phone}
      keepsMain
      lead={page.back ? <IconButton icon={ArrowLeftIcon} label={page.back.label} onClick={page.back.go} /> : null}
      name={() => <span data-slot="bar-title">{page.title}</span>}
      field={null}
      lens={null}
      rest={[]}
    >
      {null}
    </BarRow>
  )
}
