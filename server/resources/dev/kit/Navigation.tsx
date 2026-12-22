import { useState } from 'react'
import { ClockIcon, FilterIcon, FolderIcon, HardDriveIcon, StarIcon, TagIcon } from 'lucide-react'
import { AppHeader } from '@/ui/AppHeader'
import { Button } from '@/ui/Button'
import { Crumbs } from '@/ui/Crumbs'
import { Dot } from '@/ui/kit'
import { NavAction, NavItem } from '@/ui/NavItem'
import { SideList } from '@/ui/SideList'
import { StepHeader } from '@/ui/StepHeader'
import { Steps } from '@/ui/Steps'
import { Tabs } from '@/ui/Tabs'
import { Cell, Group, noop, Wide } from './Cell'
import { MENU } from './entries'

const STEPS = ['Account', 'Storage', 'Finish']

export function Navigation() {
  const [tab, setTab] = useState('info')
  const [shown, setShown] = useState(true)
  return (
    <Group title="Navigation">
      <Cell title="Side navigation">
        <div className="grid w-56 gap-px">
          <NavItem href="#files" icon={HardDriveIcon} label="My files" active />
          <NavItem href="#recent" icon={ClockIcon} label="Recent" active={false} count={4} />
          <NavItem href="#starred" icon={StarIcon} label="Starred" active={false} />
          <NavItem href="#nested" icon={FolderIcon} label="Nested" active={false} indent={1} />
          <NavAction icon={FilterIcon} label="Rules" onClick={noop} />
          <SideList title="Labels" add={{ label: 'New label', onClick: noop }} items={[{ id: 'team', label: 'Team', icon: TagIcon, href: '#team', menu: MENU.slice(0, 2), menuLabel: 'More for Team' }]} />
          <SideList title="Calendars" collapsible items={[{ id: 'own', label: 'Personal', icon: <Dot signal="blue" />, check: { checked: shown, onChange: setShown } }]} />
        </div>
      </Cell>
      <Cell title="Tabs">
        <Wide><Tabs label="Panel" value={tab} divided tabs={[{ id: 'info', label: 'Info' }, { id: 'activity', label: 'Activity' }, { id: 'versions', label: 'Versions' }]} onChange={setTab} /></Wide>
      </Cell>
      <Cell title="Header and path">
        <Wide><AppHeader heading="h2" title="Users" actions={<Button variant="filled" compact>Add user</Button>} /></Wide>
        <Wide><Crumbs label="Path" items={[{ id: 'a', label: 'My files', href: '#a' }, { id: 'b', label: 'Website', href: '#b' }, { id: 'c', label: 'Drafts' }]} /></Wide>
      </Cell>
      <Cell title="Steps">
        <Wide><StepHeader label="Setup" steps={STEPS} current={1} /></Wide>
        <Wide><Steps label="Progress" steps={STEPS} current={1} /></Wide>
      </Cell>
    </Group>
  )
}
