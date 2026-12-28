// Search results: texts with the found words marked, and where in an issue they were found.
import { MessageSquare, Paperclip } from 'lucide-react'
import type { Highlight, HighlightPart } from '../api'
import { t } from '../i18n'

/** Text with the found words marked (plain text while there's nothing to mark). */
export function Marked({ parts, text }: { parts?: HighlightPart[]; text?: string }) {
  if (!parts) return <>{text}</>
  return <>{parts.map((p, n) => (p.hit ? <mark key={n}>{p.text}</mark> : <span key={n}>{p.text}</span>))}</>
}

/** The passage a search found in an issue's description, a comment or a file. */
export function FoundIn({ highlight }: { highlight?: Highlight }) {
  const e = highlight?.excerpt
  if (!e) return null
  return (
    <span className="found-in">
      {e.in === 'comment' && <><MessageSquare size={12} role="img" aria-label={t('In a comment')} />{' '}</>}
      {e.file && <><Paperclip size={12} role="img" aria-label={t('In a file')} />{' '}</>}
      {e.in === 'file' && <><strong>{e.file}</strong>{' · '}</>}
      <Marked parts={e.parts} />
    </span>
  )
}
