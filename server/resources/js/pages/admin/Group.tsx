import { Head } from '@inertiajs/react'
import type { GroupUsageView, GroupView, Person } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { GroupDetail } from '@/features/admin'

export default function Group(props: { group: GroupView; members: Person[]; candidates: Person[]; usage: GroupUsageView }) {
  return (
    <>
      <Head title={props.group.name} />
      <GroupDetail key={props.group.id} {...props} />
    </>
  )
}

Group.layout = SuiteLayout
