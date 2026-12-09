// Files for an issue: the workspace's upload rules (checked before sending; the server checks
// again and scans) and attaching them, from the attachments area or put into a text.
import { t } from '../i18n'
import { useQueryClient } from '@tanstack/react-query'
import { api } from '../api'
import { useMe, useToast } from '../ui'
import type { Placed } from './Editor'

export function useUploads() {
  const me = useMe().data
  const toast = useToast()
  const qc = useQueryClient()
  /** Whether the files may be uploaded; says why not. */
  const allowed = (files: File[]) => {
    const rules = me?.workspace?.uploads ?? {}
    const limit = rules.maxMb ?? me?.workspace?.maxUploadMb
    for (const f of files) {
      const ending = f.name.includes('.') ? f.name.split('.').pop()!.toLowerCase() : ''
      if (ending && rules.blockedTypes?.includes(ending)) {
        toast(t('{name}: .{ending} files can’t be uploaded here', { name: f.name, ending }))
        return false
      }
      if (limit && f.size > limit * 1024 * 1024) {
        toast(t('{name} is larger than {max} MB, the most files may be here', { name: f.name, max: limit }))
        return false
      }
    }
    return true
  }
  /** Attaches files to an issue; `quiet` when they go into a text (no "Uploaded" note). */
  const attach = async (key: string, files: FileList | File[], quiet = false): Promise<Placed[]> => {
    const list = Array.from(files)
    if (!list.length || !allowed(list)) return []
    const form = new FormData()
    list.forEach((f) => form.append('file', f))
    try {
      const out = await api.upload<Placed[]>(`/issues/${key}/attachments`, form)
      qc.invalidateQueries({ queryKey: ['issue', key] })
      if (!quiet) toast(t('Uploaded'))
      return out
    } catch (e) {
      toast((e as Error).message)
      return []
    }
  }
  return { allowed, attach }
}

/** The document with the addresses in `urls` (images and links) replaced. */
export function replaceUrls(doc: any, urls: Map<string, string>): any {
  if (Array.isArray(doc)) return doc.map((d) => replaceUrls(d, urls))
  if (!doc || typeof doc !== 'object') return doc
  const out: any = {}
  for (const [k, v] of Object.entries(doc)) out[k] = (k === 'src' || k === 'href') && typeof v === 'string' && urls.has(v) ? urls.get(v) : replaceUrls(v, urls)
  return out
}

/** The `blob:` addresses a document uses (files put in before the issue exists). */
export function blobUrls(doc: any, out = new Set<string>()): Set<string> {
  if (Array.isArray(doc)) doc.forEach((d) => blobUrls(d, out))
  else if (doc && typeof doc === 'object')
    for (const [k, v] of Object.entries(doc)) {
      if ((k === 'src' || k === 'href') && typeof v === 'string' && v.startsWith('blob:')) out.add(v)
      else blobUrls(v, out)
    }
  return out
}
