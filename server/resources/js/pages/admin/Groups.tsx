import { Head } from '@inertiajs/react'
import type { GroupView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { GroupsView } from '@/features/admin'
import { useT } from '@/i18n'

export default function Groups({ groups }: { groups: GroupView[] }) {
  const t = useT()
  return (
    <>
      <Head title={t('admin.nav.groups')} />
      <GroupsView groups={groups} />
    </>
  )
}

Groups.layout = SuiteLayout
