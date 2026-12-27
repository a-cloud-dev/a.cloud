import type { CoverMark, LeadMark, TrailMark } from '@a-cloud/ui/marks'
import { urls } from '@/http/url'
import { FilePicture } from '@/ui/FilePicture'
import { CoverPicture, CoverSign } from '@/ui/TileCover'
import { type Session } from './session.ts'
import { assetAddress } from './pageFiles.ts'

export const isCover = (mark: LeadMark | TrailMark): mark is CoverMark => mark.kind === 'preview' || mark.kind === 'picture' || mark.kind === 'sign'

export function Cover({ session, mark, title, large }: { session: Session; mark: CoverMark; title: string; large?: boolean }) {
  switch (mark.kind) {
    case 'preview':
      return <FilePicture src={urls.thumbnail({ id: Number(mark.file), etag: mark.version })} name={mark.name ?? title} large={large} />
    case 'picture':
      return <CoverPicture src={assetAddress(session.plugin, mark.asset)} whole={mark.whole} large={large} />
    case 'sign':
      return <CoverSign icon={mark.icon} signal={mark.signal} large={large} />
  }
}
