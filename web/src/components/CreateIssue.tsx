import { t } from '../i18n'
import { useEffect, useRef, useState } from 'react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { api, type Issue, type Priority } from '../api'
import { Lozenge, Modal, useProject, useProjects, useToast } from '../ui'
import { TypeIcon } from '../icons'
import { RichText, EMPTY_DOC, isEmptyDoc, type Placed } from './Editor'
import { blobUrls, replaceUrls, useUploads } from './uploads'
import { DateValue, LabelsEditor, ParentPicker, PersonPicker, PriorityPicker, SecurityPicker } from './fields'
import { refreshIssues } from './IssueView'
import { FieldInput, isFilled, requirementLabel, toFields } from './Transition'
import type { Template } from './TemplateSettings'

/** `{date}`, `{week}`, `{month}` in a template title, as the server fills them. */
function fillTitle(title: string): string {
  const d = new Date()
  const iso = (x: Date) => x.toISOString().slice(0, 10)
  const thursday = new Date(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()))
  thursday.setUTCDate(thursday.getUTCDate() + 4 - (thursday.getUTCDay() || 7))
  const week = Math.ceil(((thursday.getTime() - Date.UTC(thursday.getUTCFullYear(), 0, 1)) / 86400000 + 1) / 7)
  return title.replace('{date}', iso(d)).replace('{week}', `${thursday.getUTCFullYear()}-W${String(week).padStart(2, '0')}`).replace('{month}', iso(d).slice(0, 7))
}

export interface CreateDefaults {
  projectKey?: string
  statusId?: string
  sprintId?: string | null
  parentId?: string
  typeId?: string
  dueDate?: string
  startDate?: string
  assigneeId?: string
}

const LAST_PROJECT = 'tc-last-project'

export default function CreateIssue({ defaults, onClose, onCreated }: { defaults?: CreateDefaults; onClose: () => void; onCreated?: (i: Issue) => void }) {
  const projects = useProjects()
  const qc = useQueryClient()
  const toast = useToast()
  const writable = (projects.data ?? []).filter((p) => !p.archivedAt && (p.role === 'member' || p.role === 'admin'))
  const remembered = (() => {
    try {
      return localStorage.getItem(LAST_PROJECT) ?? undefined
    } catch {
      return undefined
    }
  })()
  const [projectKey, setProjectKey] = useState<string | undefined>(defaults?.projectKey ?? remembered)
  useEffect(() => {
    if (!projectKey && writable.length) setProjectKey(writable[0].key)
    if (projectKey && writable.length && !writable.some((p) => p.key === projectKey)) setProjectKey(writable[0].key)
  }, [projectKey, writable])
  const project = useProject(projectKey).data
  const [typeId, setTypeId] = useState<string | undefined>(defaults?.typeId)
  const templates = useQuery({ queryKey: ['templates', projectKey], queryFn: () => api.get<Template[]>(`/projects/${projectKey}/templates`), enabled: !!projectKey })
  const [templateId, setTemplateId] = useState('')
  const type = project?.types.find((x) => x.id === typeId) ?? project?.types.find((x) => x.level === 0) ?? project?.types[0]
  const [title, setTitle] = useState('')
  const [desc, setDesc] = useState<any>(null)
  const [descKey, setDescKey] = useState(0)
  // files put into the description: shown from the browser until the issue exists, then attached
  const { allowed, attach } = useUploads()
  const pending = useRef(new Map<string, File>())
  useEffect(() => () => pending.current.forEach((_, url) => URL.revokeObjectURL(url)), [])
  const hold = async (files: File[]): Promise<Placed[]> => {
    if (!allowed(files)) return []
    return files.map((f) => {
      const url = URL.createObjectURL(f)
      pending.current.set(url, f)
      return { name: f.name, mime: f.type, url }
    })
  }
  const [assignee, setAssignee] = useState<{ id: string; name: string } | null>(null)
  const [priority, setPriority] = useState<Priority>('medium')
  const [labels, setLabels] = useState<string[]>([])
  const [due, setDue] = useState<string | null>(defaults?.dueDate ?? null)
  const [parent, setParent] = useState<Issue['parent']>(null)
  // undefined: the project's default level
  const [security, setSecurity] = useState<{ id: string; name: string } | null | undefined>(undefined)
  useEffect(() => setSecurity(undefined), [projectKey])
  const defaultLevel = project?.securityLevels?.find((l) => l.isDefault) ?? null
  const level = security === undefined ? (defaultLevel ? { id: defaultLevel.id, name: defaultLevel.name } : null) : security
  // what the type requires and hides; required fields the dialog has no control of its own for
  const required = type?.fields?.required ?? []
  const hidden = type?.fields?.hidden ?? []
  const shows = (k: string) => !hidden.includes(k)
  const BUILT_IN = ['assignee', 'labels', 'dueDate']
  const extraKeys = required.filter((k) => !BUILT_IN.includes(k) && (!k.startsWith('custom:') || project?.fields.some((f) => f.id === k.slice(7))))
  const [extra, setExtra] = useState<Record<string, unknown>>({})
  const req = (k: string) => (required.includes(k) ? <span className="tr-req"> {t('required')}</span> : null)
  const [another, setAnother] = useState(false)
  const [busy, setBusy] = useState(false)
  // the type's template fills an untouched description (and follows the type while untouched)
  const [applied, setApplied] = useState<string | null>(null)
  useEffect(() => {
    if (!type) return
    const untouched = desc === null || isEmptyDoc(desc) || (applied !== null && JSON.stringify(desc) === applied)
    if (!untouched) return
    const next = type.template ?? null
    setDesc(next)
    setApplied(next ? JSON.stringify(next) : null)
    setDescKey((k) => k + 1)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [type?.id])

  const submit = async () => {
    if (!project || !title.trim() || !type) return
    const missing = [
      ...(required.includes('assignee') && !assignee && !defaults?.assigneeId ? ['assignee'] : []),
      ...(required.includes('labels') && !labels.length ? ['labels'] : []),
      ...(required.includes('dueDate') && !due ? ['dueDate'] : []),
      ...extraKeys.filter((k) => !isFilled(extra[k])),
    ]
    if (missing.length) {
      toast(t('A {type} needs {fields}', { type: type.name, fields: missing.map((k) => requirementLabel(k, project)).join(', ') }))
      return
    }
    setBusy(true)
    try {
      const body: Record<string, unknown> = {
        projectKey: project.key,
        title,
        typeId: type.id,
        priority,
        labels,
        assigneeId: assignee?.id ?? defaults?.assigneeId ?? null,
        dueDate: due,
        startDate: defaults?.startDate,
        description: desc && !isEmptyDoc(desc) ? desc : null,
        ...toFields(Object.fromEntries(extraKeys.map((k) => [k, extra[k]]))),
      }
      if (templateId) body.templateId = templateId
      if (security !== undefined) body.securityLevelId = security?.id ?? null
      if (parent) body.parentId = parent.id
      else if (defaults?.parentId) body.parentId = defaults.parentId
      if (defaults?.sprintId !== undefined && project.kind === 'scrum') body.sprintId = defaults.sprintId
      const created = await api.post<Issue>('/issues', body)
      if (defaults?.statusId && defaults.statusId !== created.status.id) await api.patch(`/issues/${created.key}`, { statusId: defaults.statusId })
      const used = [...blobUrls(body.description)].filter((u) => pending.current.has(u))
      if (used.length) {
        const placed = await attach(created.key, used.map((u) => pending.current.get(u)!), true)
        // (a file that couldn't be attached leaves its name)
        const urls = new Map(used.map((u, i) => [u, placed[i]?.url ?? '']))
        await api.patch(`/issues/${created.key}`, { description: replaceUrls(body.description, urls) })
      }
      try {
        localStorage.setItem(LAST_PROJECT, project.key)
      } catch {
        /* ignore */
      }
      refreshIssues(qc)
      onCreated?.(created)
      if (another) {
        setTitle('')
        toast(t('Created {key}', { key: created.key }))
      } else {
        toast(t('Created {key}', { key: created.key }), {
          label: t('Open [[action]]'),
          run: () => {
            const url = new URL(window.location.href)
            url.searchParams.set('issue', created.key)
            window.history.pushState({}, '', url)
            window.dispatchEvent(new PopStateEvent('popstate'))
          },
        })
        onClose()
      }
    } catch (e) {
      toast((e as Error).message)
    } finally {
      setBusy(false)
    }
  }

  return (
    <Modal
      title={t('Create issue')}
      onClose={onClose}
      width={720}
      footer={
        <>
          <label className="row small muted" style={{ marginInlineEnd: 'auto' }}>
            <input type="checkbox" checked={another} onChange={(e) => setAnother(e.target.checked)} /> {t('Create another')}
          </label>
          <button className="btn" onClick={onClose}>{t('Cancel')}</button>
          <button className="btn btn-primary" disabled={busy || !title.trim() || !project} onClick={submit}>{t('Create')}</button>
        </>
      }
    >
      {(templates.data ?? []).length > 0 && (
        <div className="field" style={{ maxWidth: 360 }}>
          <label htmlFor="ci-template">{t('Template')}</label>
          <select
            id="ci-template"
            className="select"
            value={templateId}
            onChange={(e) => {
              const tp = templates.data?.find((x) => x.id === e.target.value)
              setTemplateId(tp?.id ?? '')
              if (!tp) return
              if (tp.fields.typeId) setTypeId(tp.fields.typeId)
              if (tp.title) setTitle(fillTitle(tp.title))
              if (tp.fields.priority) setPriority(tp.fields.priority)
              setLabels(tp.fields.labels ?? [])
              if (tp.description) {
                setDesc(tp.description)
                setApplied(null) // counts as written: changing the type keeps it
                setDescKey((k) => k + 1)
              }
            }}
          >
            <option value="">{t('No template')}</option>
            {templates.data?.map((tp) => <option key={tp.id} value={tp.id}>{tp.name}</option>)}
          </select>
          {templateId && (templates.data?.find((x) => x.id === templateId)?.subtasks.length ?? 0) > 0 && (
            <span className="field-hint">{t('Its {count} sub-tasks are created too.', { count: templates.data?.find((x) => x.id === templateId)?.subtasks.length ?? 0 })}</span>
          )}
        </div>
      )}
      <div className="row-wrap" style={{ marginBottom: 12 }}>
        <div className="field" style={{ margin: 0, minWidth: 200 }}>
          <label htmlFor="ci-project">{t('Project')}</label>
          <select id="ci-project" className="select" value={projectKey ?? ''} onChange={(e) => { setProjectKey(e.target.value); setTypeId(undefined); setParent(null) }}>
            {writable.map((p) => <option key={p.id} value={p.key}>{p.name} ({p.key})</option>)}
          </select>
        </div>
        <div className="field" style={{ margin: 0, minWidth: 160 }}>
          <label htmlFor="ci-type">{t('Type')}</label>
          <div className="row" style={{ gap: 6 }}>
            {type && <TypeIcon icon={type.icon} color={type.color} size={20} />}
            <select id="ci-type" className="select" value={type?.id ?? ''} onChange={(e) => setTypeId(e.target.value)}>
              {project?.types.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}
            </select>
          </div>
        </div>
      </div>
      <div className="field">
        <label htmlFor="ci-title">{t('Title')}</label>
        <input
          id="ci-title"
          className="input"
          autoFocus
          value={title}
          placeholder={t('A short summary of the work')}
          onChange={(e) => setTitle(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && (e.metaKey || e.ctrlKey || !e.shiftKey)) {
              e.preventDefault()
              void submit()
            }
          }}
        />
        <SimilarIssues project={projectKey} title={title} />
      </div>
      <div className="field">
        <span className="field-label">{t('Description')}</span>
        <RichText key={`${descKey}-${projectKey}`} boxed value={desc ?? EMPTY_DOC} onChange={setDesc} upload={hold} placeholder={t('Context, acceptance criteria… @ mentions, # issues')} />
      </div>
      {project && (
        <div className="row-wrap" style={{ gap: 16 }}>
          {shows('assignee') && (
            <div className="field" style={{ minWidth: 200 }}>
              <span className="field-label">{t('Assignee')}{req('assignee')}</span>
              <PersonPicker value={assignee} onChange={(id) => setAssignee(id ? { id, name: '' } : null)} />
            </div>
          )}
          {shows('priority') && (
            <div className="field">
              <span className="field-label">{t('Priority')}</span>
              <PriorityPicker value={priority} onChange={setPriority} />
            </div>
          )}
          {shows('labels') && (
            <div className="field">
              <span className="field-label">{t('Labels')}{req('labels')}</span>
              <LabelsEditor value={labels} onChange={setLabels} />
            </div>
          )}
          {shows('dueDate') && (
            <div className="field">
              <span className="field-label">{t('Due')}{req('dueDate')}</span>
              <DateValue value={due} onChange={setDue} />
            </div>
          )}
          {extraKeys.map((k) => (
            <div className="field" key={k} style={{ minWidth: 160 }}>
              <span className="field-label">{requirementLabel(k, project)}{req(k)}</span>
              <FieldInput k={k} project={project} value={extra[k]} onChange={(v) => setExtra((o) => ({ ...o, [k]: v }))} />
            </div>
          ))}
          {(project.securityLevels?.length ?? 0) > 0 && shows('security') && (
            <div className="field" style={{ minWidth: 180 }}>
              <span className="field-label">{t('Security')}</span>
              <SecurityPicker
                creating
                project={project}
                value={level}
                onChange={(id) => {
                  const l = project.securityLevels.find((x) => x.id === id)
                  setSecurity(l ? { id: l.id, name: l.name } : null)
                }}
              />
            </div>
          )}
          {type && type.level <= 0 && !defaults?.parentId && (
            <div className="field" style={{ minWidth: 220 }}>
              <span className="field-label">{type.level < 0 ? t('Parent') : t('Epic')}</span>
              <ParentPicker value={parent} projectKey={project.key} epicsOnly={type.level === 0} onChange={async (id) => {
                if (!id) return setParent(null)
                const p = await api.get<Issue>(`/issues/${id}`)
                setParent({ id: p.id, key: p.key, title: p.title, color: p.type.color })
              }} />
            </div>
          )}
        </div>
      )}
      <AssigneeName assignee={assignee} setAssignee={setAssignee} />
    </Modal>
  )
}

/** PersonPicker reports ids; keep the name for the button. */
function AssigneeName({ assignee, setAssignee }: { assignee: { id: string; name: string } | null; setAssignee: (a: { id: string; name: string } | null) => void }) {
  const people = useQueryClient().getQueryData<{ id: string; name: string }[]>(['people'])
  useEffect(() => {
    if (assignee && !assignee.name) {
      const p = people?.find((x) => x.id === assignee.id)
      if (p) setAssignee({ id: p.id, name: p.name })
    }
  }, [assignee, people, setAssignee])
  return null
}

/** Issues with a similar title or description while one is being written: maybe it's there already. */
function SimilarIssues({ project, title }: { project?: string; title: string }) {
  const [q, setQ] = useState('')
  useEffect(() => {
    const id = setTimeout(() => setQ(title.trim()), 450)
    return () => clearTimeout(id)
  }, [title])
  const enough = q.split(/[^\p{L}\p{N}]+/u).filter((w) => w.length >= 3).length >= 2
  const found = useQuery({
    queryKey: ['similar', project, q],
    queryFn: () => api.get<Issue[]>(`/issues/similar?q=${encodeURIComponent(q)}${project ? `&project=${encodeURIComponent(project)}` : ''}`),
    enabled: enough,
    staleTime: 60_000,
  })
  const list = enough ? (found.data ?? []) : []
  if (list.length === 0) return null
  return (
    <div className="ci-similar" role="status">
      <span className="faint small">{t('Maybe it’s there already:')}</span>
      <ul>
        {list.map((i) => (
          <li key={i.id}>
            <a href={`/issues/${i.key}`} target="_blank" rel="noopener noreferrer">
              <span className="ci-similar-key">{i.key}</span> {i.title}
            </a>
            <Lozenge name={i.status.name} category={i.status.category} color={i.status.color} />
          </li>
        ))}
      </ul>
    </div>
  )
}
