import { Component, type ReactNode } from 'react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Empty } from '@/ui/Empty'

type Props = { of: unknown; retry: () => void; children: ReactNode }
type State = { failed: boolean; of: unknown }

function Broken({ reload }: { reload: () => void }) {
  const t = useT()
  return <Empty role="alert" title={t('plugin.failed.part')} action={<Button variant="outlined" onClick={reload}>{t('plugin.reload')}</Button>} />
}

export class PartBoundary extends Component<Props, State> {
  state: State = { failed: false, of: this.props.of }

  static getDerivedStateFromError(): Partial<State> {
    return { failed: true }
  }

  static getDerivedStateFromProps(props: Props, state: State): State | null {
    return props.of === state.of ? null : { failed: false, of: props.of }
  }

  reload = () => {
    this.setState({ failed: false })
    this.props.retry()
  }

  render() {
    return this.state.failed ? <Broken reload={this.reload} /> : this.props.children
  }
}
