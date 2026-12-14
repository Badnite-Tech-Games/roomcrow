import { useEffect, useMemo, useRef, useState } from 'react'
import { CalendarDays, ChevronLeft, ChevronRight, Search } from 'lucide-react'
import { api, ApiError, fmtTime, type Room, type SchedEv } from '../api'
import { locale, t } from '../i18n'
import { EventSheet } from './EventSheet'
import { Sheet } from './Devices'
import type { Data } from './Admin'
import '../schedule.css'

type View = 'day' | 'week' | 'month' | 'year' | 'agenda'
const VIEWS: View[] = ['day', 'week', 'month', 'year', 'agenda']
const VIEW_LABEL: Record<View, string> = { day: 'Gün', week: 'Hafta', month: 'Ay', year: 'Yıl', agenda: 'Ajanda' }
type Sum = { day: string; room_id: number; n: number; minutes: number }

const pad = (n: number) => String(n).padStart(2, '0')
const ymd = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
const addDays = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n)
const sod = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate())
const sec = (d: Date) => Math.floor(d.getTime() / 1000)
const unix = (date: string, time: string) => Math.floor(new Date(`${date}T${time}`).getTime() / 1000)
const mondayOf = (d: Date) => addDays(sod(d), -((d.getDay() + 6) % 7))
const fmtDay = (d: Date, o: Intl.DateTimeFormatOptions) => d.toLocaleDateString(locale(), o)
const WEEKDAYS = () => Array.from({ length: 7 }, (_, i) => fmtDay(new Date(2024, 0, 1 + i), { weekday: 'short' }))
const hours = (s: number) => t('{h} sa', { h: (Math.round(s / 360) / 10).toLocaleString(locale()) })

/** Meeting colour from its title: dark enough for white text in light and dark mode. */
const hash = (s: string) => {
  let h = 0
  for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0
  return Math.abs(h) % 360
}
const titleColor = (e: SchedEv) => `hsl(${hash(e.title)} 50% 30%)`
const roomColor = (id: number) => `hsl(${Math.round(id * 137.5) % 360} 50% 30%)`

/** Which range the view needs, as [from, to) unix seconds. */
function rangeOf(view: View, a: Date): [number, number] {
  if (view === 'day') return [sec(sod(a)), sec(addDays(a, 1))]
  if (view === 'week') return [sec(mondayOf(a)), sec(addDays(mondayOf(a), 7))]
  if (view === 'month') {
    const g = mondayOf(new Date(a.getFullYear(), a.getMonth(), 1))
    return [sec(g), sec(addDays(g, 42))]
  }
  if (view === 'year') return [sec(new Date(a.getFullYear(), 0, 1)), sec(new Date(a.getFullYear() + 1, 0, 1))]
  return [sec(sod(a)), sec(addDays(a, 30))]
}

function step(view: View, a: Date, n: number) {
  if (view === 'day') return addDays(a, n)
  if (view === 'week') return addDays(a, 7 * n)
  if (view === 'month') return new Date(a.getFullYear(), a.getMonth() + n, 1)
  if (view === 'year') return new Date(a.getFullYear() + n, a.getMonth(), 1)
  return addDays(a, 30 * n)
}

function titleOf(view: View, a: Date) {
  if (view === 'day') return fmtDay(a, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })
  if (view === 'week') {
    const m = mondayOf(a)
    return `${fmtDay(m, { day: 'numeric', month: 'short' })} – ${fmtDay(addDays(m, 6), { day: 'numeric', month: 'short', year: 'numeric' })}`
  }
  if (view === 'month') return fmtDay(a, { month: 'long', year: 'numeric' })
  if (view === 'year') return String(a.getFullYear())
  return `${fmtDay(a, { day: 'numeric', month: 'short' })} – ${fmtDay(addDays(a, 29), { day: 'numeric', month: 'short', year: 'numeric' })}`
}

/** Side-by-side columns for meetings that overlap in time. */
function layout(evs: SchedEv[]) {
  const out: { e: SchedEv; col: number; cols: number }[] = []
  let cluster: { e: SchedEv; col: number }[] = []
  let ends: number[] = []
  let clusterEnd = 0
  const flush = () => {
    for (const c of cluster) out.push({ ...c, cols: ends.length })
    cluster = []
    ends = []
  }
  for (const e of [...evs].sort((a, b) => a.starts_at - b.starts_at || b.ends_at - a.ends_at)) {
    if (cluster.length && e.starts_at >= clusterEnd) flush()
    let col = ends.findIndex((x) => x <= e.starts_at)
    if (col < 0) col = ends.length
    ends[col] = e.ends_at
    clusterEnd = Math.max(clusterEnd, e.ends_at)
    cluster.push({ e, col })
  }
  flush()
  return out
}

const evTip = (e: SchedEv, room?: Room) =>
  [e.title, `${fmtTime(e.starts_at)}–${fmtTime(e.ends_at)}`, room?.name, e.organizer].filter(Boolean).join(' · ')

/** Calendar of every room: day, week, month, year and agenda views, with click-to-book. */
export function SchedulePage({ data }: { data: Data }) {
  const canBook = data.can('events')
  const [view, setView] = useState<View>('day')
  const [anchor, setAnchor] = useState(() => sod(new Date()))
  const [picked, setPicked] = useState<number[]>([])
  const [q, setQ] = useState('')
  const [events, setEvents] = useState<SchedEv[]>([])
  const [sums, setSums] = useState<Sum[]>([])
  const [loaded, setLoaded] = useState('')
  const [now, setNow] = useState(Date.now() / 1000)
  const [edit, setEdit] = useState<SchedEv | null>(null)
  const [book, setBook] = useState<{ room: Room; at: number; mins: number } | null>(null)
  const [from, to] = useMemo(() => rangeOf(view, anchor), [view, anchor])
  const key = `${view}:${from}:${to}:${data.tick}`

  useEffect(() => {
    let live = true
    const done = () => live && setLoaded(key)
    if (view === 'year') {
      const off = -new Date().getTimezoneOffset()
      api<Sum[]>(`/api/schedule/summary?from=${from}&to=${to}&tz_offset_min=${off}`)
        .then((r) => live && setSums(r))
        .catch((e) => data.toast(e.message))
        .finally(done)
    } else {
      api<SchedEv[]>(`/api/schedule?from=${from}&to=${to}`)
        .then((r) => live && setEvents(r))
        .catch((e) => data.toast(e.message))
        .finally(done)
    }
    return () => {
      live = false
    }
  }, [key])
  useEffect(() => {
    const i = setInterval(() => setNow(Date.now() / 1000), 30000)
    return () => clearInterval(i)
  }, [])
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tg = e.target as HTMLElement
      if (e.ctrlKey || e.metaKey || e.altKey || edit || book || /INPUT|SELECT|TEXTAREA/.test(tg.tagName)) return
      if (e.key === 'ArrowLeft') setAnchor((a) => step(view, a, -1))
      else if (e.key === 'ArrowRight') setAnchor((a) => step(view, a, 1))
      else if (e.key === 't') setAnchor(sod(new Date()))
      else return
      e.preventDefault()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [view, edit, book])

  const loading = loaded !== key
  const roomOf = useMemo(() => new Map(data.rooms.map((r) => [r.id, r])), [data.rooms])
  const shown = picked.length ? data.rooms.filter((r) => picked.includes(r.id)) : data.rooms
  const shownIds = useMemo(() => new Set(shown.map((r) => r.id)), [shown])
  const byRoom = shown.length > 1 && view !== 'day'
  const colorOf = (e: SchedEv) => (byRoom ? roomColor(e.room_id) : titleColor(e))
  const needle = q.trim().toLowerCase()
  const evs = useMemo(
    () => events.filter((e) => shownIds.has(e.room_id) && (!needle || `${e.title} ${e.organizer ?? ''}`.toLowerCase().includes(needle))),
    [events, shownIds, needle],
  )
  const live = (e: SchedEv) => e.starts_at <= now && e.ends_at > now
  const open = (e: SchedEv) => setEdit(e)
  const goDay = (d: Date) => {
    setAnchor(sod(d))
    setView('day')
  }
  const quick = (room: Room | undefined, at: number, mins = 60) => canBook && room && setBook({ room, at, mins })
  const toggle = (id: number) => setPicked((p) => (p.includes(id) ? p.filter((x) => x !== id) : [...p, id]))
  const freeNow = data.rooms.filter((r) => !events.some((e) => e.room_id === r.id && live(e))).length
  const showsToday = now >= from && now < to

  return (
    <main className="main sc">
      <header className="toolbar sc-bar">
        <div>
          <h1>{t('Program')}</h1>
          <p className="muted">
            {titleOf(view, anchor)}
            {showsToday && view !== 'year' && ` · ${t('Şu an müsait: {n} / {m} oda', { n: freeNow, m: data.rooms.length })}`}
          </p>
        </div>
        <div className="toolbar-actions sc-nav">
          <div className="sc-seg" role="tablist" aria-label={t('Takvim görünümü')}>
            {VIEWS.map((v) => (
              <button key={v} role="tab" aria-selected={view === v} className={view === v ? 'on' : ''} onClick={() => setView(v)}>
                {t(VIEW_LABEL[v])}
              </button>
            ))}
          </div>
          <button className="icon-btn" aria-label={t('Önceki')} onClick={() => setAnchor(step(view, anchor, -1))}>
            <ChevronLeft size={18} />
          </button>
          <input type="date" className="chip-input" aria-label={t('Tarih')} value={ymd(anchor)} onChange={(e) => e.target.value && setAnchor(sod(new Date(`${e.target.value}T12:00`)))} />
          <button className="btn" onClick={() => setAnchor(sod(new Date()))}>
            {t('Bugün')}
          </button>
          <button className="icon-btn" aria-label={t('Sonraki')} onClick={() => setAnchor(step(view, anchor, 1))}>
            <ChevronRight size={18} />
          </button>
        </div>
      </header>

      {data.rooms.length === 0 ? (
        <p className="muted pad-page">{t('Önce Odalar sayfasından bir oda ekleyin.')}</p>
      ) : (
        <div className="content">
          <div className="sc-filters">
            <label className="sc-search">
              <Search size={14} />
              <input value={q} onChange={(e) => setQ(e.target.value)} placeholder={t('Toplantı ara…')} aria-label={t('Toplantı ara…')} />
            </label>
            <div className="sc-chips">
              <button className={`sc-chip${picked.length === 0 ? ' on' : ''}`} onClick={() => setPicked([])}>
                {t('Tüm odalar')}
              </button>
              {data.rooms.map((r) => (
                <button key={r.id} className={`sc-chip${picked.includes(r.id) ? ' on' : ''}`} onClick={() => toggle(r.id)}>
                  <i style={{ background: byRoom ? roomColor(r.id) : 'var(--label-2)' }} />
                  {r.name}
                </button>
              ))}
            </div>
          </div>

          {view !== 'year' && <Summary evs={evs} from={from} to={to} rooms={roomOf} loading={loading} />}
          {view === 'year' && <YearSummary sums={sums.filter((s) => shownIds.has(s.room_id))} rooms={roomOf} loading={loading} />}

          {loading ? (
            <div className="sc-skel" aria-busy="true">
              {Array.from({ length: 6 }, (_, i) => (
                <i key={i} style={{ width: `${55 + ((i * 37) % 45)}%` }} />
              ))}
            </div>
          ) : view === 'day' ? (
            <DayView rooms={shown} evs={evs} from={from} to={to} now={now} canBook={canBook} live={live} onEdit={open} onBook={quick} />
          ) : view === 'week' ? (
            <WeekView evs={evs} from={from} now={now} canBook={canBook} color={colorOf} rooms={roomOf} shown={shown} live={live} onEdit={open} onBook={quick} onDay={goDay} />
          ) : view === 'month' ? (
            <MonthView evs={evs} anchor={anchor} now={now} color={colorOf} live={live} onEdit={open} onDay={goDay} />
          ) : view === 'year' ? (
            <YearView sums={sums.filter((s) => shownIds.has(s.room_id))} year={anchor.getFullYear()} onDay={goDay} onMonth={(m) => { setAnchor(new Date(anchor.getFullYear(), m, 1)); setView('month') }} />
          ) : (
            <AgendaView evs={evs} anchor={anchor} rooms={roomOf} color={colorOf} live={live} onEdit={open} />
          )}

          <div className="sc-legend">
            <span><i className="sc-dot live" /> {t('Şu an süren')}</span>
            <span><i className="sc-dot free" /> {t('Oda müsait')}</span>
            <span><i className="sc-dot busy" /> {t('Oda dolu')}</span>
            <span className="muted">{byRoom ? t('Renkler odaya göre') : t('Renkler toplantı başlığına göre')}</span>
            {canBook && view !== 'year' && view !== 'agenda' && <span className="muted">{t('Rezervasyon için boş bir yere tıklayın')}</span>}
          </div>
        </div>
      )}

      {edit && <EventSheet ev={edit} data={data} onClose={() => setEdit(null)} />}
      {book && <QuickBook rooms={data.rooms} room={book.room} at={book.at} mins={book.mins} data={data} onClose={() => setBook(null)} />}
    </main>
  )
}

/* ---------- summary strip ---------- */

function Stat({ label, value, children }: { label: string; value: string; children?: React.ReactNode }) {
  return (
    <div className="sc-stat">
      <small>{label}</small>
      <b>{value}</b>
      {children}
    </div>
  )
}

function Bars({ items }: { items: { label: string; v: number }[] }) {
  const max = Math.max(...items.map((i) => i.v), 1)
  return (
    <div className="sc-hbars">
      {items.map((i) => (
        <div key={i.label} title={`${i.label}: ${hours(i.v)}`}>
          <span>{i.label}</span>
          <em><u style={{ width: `${(i.v / max) * 100}%` }} /></em>
        </div>
      ))}
    </div>
  )
}

function Spark({ vals }: { vals: number[] }) {
  const max = Math.max(...vals, 1)
  return (
    <svg className="sc-spark" viewBox="0 0 96 24" preserveAspectRatio="none" role="img" aria-label={t('Saate göre yoğunluk')}>
      {vals.map((v, i) => (
        <rect key={i} x={i * 4 + 0.5} width="3" y={24 - (v / max) * 22 - 1} height={(v / max) * 22 + 1} rx="1" className={v === max && v > 0 ? 'top' : ''}>
          <title>{`${pad(i)}:00 — ${hours(v)}`}</title>
        </rect>
      ))}
    </svg>
  )
}

function Summary({ evs, from, to, rooms, loading }: { evs: SchedEv[]; from: number; to: number; rooms: Map<number, Room>; loading: boolean }) {
  const s = useMemo(() => {
    let total = 0
    const perRoom = new Map<number, number>()
    const perHour = Array<number>(24).fill(0)
    for (const e of evs) {
      const a = Math.max(e.starts_at, from)
      const b = Math.min(e.ends_at, to)
      if (b <= a) continue
      total += b - a
      perRoom.set(e.room_id, (perRoom.get(e.room_id) ?? 0) + (b - a))
      for (let t0 = a; t0 < b; ) {
        const d = new Date(t0 * 1000)
        const nextH = Math.min(b, t0 + (3600 - d.getMinutes() * 60 - d.getSeconds()))
        perHour[d.getHours()] += nextH - t0
        t0 = nextH
      }
    }
    const top = [...perRoom].sort((x, y) => y[1] - x[1])
    const maxH = Math.max(...perHour)
    return { total, top, perHour, busyHour: maxH > 0 ? perHour.indexOf(maxH) : -1 }
  }, [evs, from, to])
  if (loading) return <div className="sc-strip sc-shimmer" />
  return (
    <div className="sc-strip">
      <Stat label={t('Toplantılar')} value={String(evs.length)} />
      <Stat label={t('Rezerve saat')} value={hours(s.total)} />
      <Stat label={t('En yoğun oda')} value={s.top[0] ? rooms.get(s.top[0][0])?.name ?? '—' : '—'}>
        <Bars items={s.top.slice(0, 3).map(([id, v]) => ({ label: rooms.get(id)?.name ?? '?', v }))} />
      </Stat>
      <Stat label={t('En yoğun saat')} value={s.busyHour >= 0 ? `${pad(s.busyHour)}:00` : '—'}>
        <Spark vals={s.perHour} />
      </Stat>
    </div>
  )
}

function YearSummary({ sums, rooms, loading }: { sums: Sum[]; rooms: Map<number, Room>; loading: boolean }) {
  if (loading) return <div className="sc-strip sc-shimmer" />
  const per = new Map<number, number>()
  let n = 0
  let min = 0
  for (const s of sums) {
    n += s.n
    min += s.minutes
    per.set(s.room_id, (per.get(s.room_id) ?? 0) + s.minutes * 60)
  }
  const top = [...per].sort((a, b) => b[1] - a[1])
  return (
    <div className="sc-strip">
      <Stat label={t('Toplantılar')} value={String(n)} />
      <Stat label={t('Rezerve saat')} value={hours(min * 60)} />
      <Stat label={t('En yoğun oda')} value={top[0] ? rooms.get(top[0][0])?.name ?? '—' : '—'}>
        <Bars items={top.slice(0, 3).map(([id, v]) => ({ label: rooms.get(id)?.name ?? '?', v }))} />
      </Stat>
    </div>
  )
}

function Empty({ text }: { text: string }) {
  return (
    <div className="sc-empty">
      <div className="sc-ill">
        <i /><i /><i />
        <CalendarDays size={30} />
      </div>
      <p>{text}</p>
    </div>
  )
}

/* ---------- day: rooms as rows ---------- */

/** Visible hours: 07-20 by default, widened to fit meetings outside them. */
function hourSpan(evs: SchedEv[], from: number, to: number): [number, number] {
  let a = 7
  let b = 20
  for (const e of evs) {
    const s = new Date(Math.max(e.starts_at, from) * 1000)
    const en = new Date(Math.min(e.ends_at, to) * 1000)
    a = Math.min(a, s.getHours())
    b = Math.max(b, en.getDate() !== s.getDate() || en.getTime() / 1000 >= to ? 24 : en.getHours() + (en.getMinutes() ? 1 : 0))
  }
  return [Math.max(0, a), Math.min(24, b)]
}

type BookFn = (room: Room | undefined, at: number, mins?: number) => unknown

function DayView({ rooms, evs, from, to, now, canBook, live, onEdit, onBook }: { rooms: Room[]; evs: SchedEv[]; from: number; to: number; now: number; canBook: boolean; live: (e: SchedEv) => boolean; onEdit: (e: SchedEv) => void; onBook: BookFn }) {
  const [h0, h1] = useMemo(() => hourSpan(evs, from, to), [evs, from, to])
  const span = (h1 - h0) * 3600
  const pct = (s: number) => `${(Math.min(Math.max((s - from - h0 * 3600) / span, 0), 1) * 100).toFixed(3)}%`
  const isToday = now >= from && now < to
  const [drag, setDrag] = useState<{ id: number; a: number; b: number } | null>(null)
  const groups = useMemo(() => {
    const m = new Map<string, Room[]>()
    for (const r of rooms) m.set(r.floor ?? '', [...(m.get(r.floor ?? '') ?? []), r])
    return [...m]
  }, [rooms])
  const at = (e: React.PointerEvent<HTMLDivElement>) => {
    const box = e.currentTarget.getBoundingClientRect()
    return from + h0 * 3600 + Math.min(Math.max((e.clientX - box.left) / box.width, 0), 1) * span
  }
  const lo = drag && Math.floor(Math.min(drag.a, drag.b) / 900) * 900
  const hi = drag && Math.ceil(Math.max(drag.a, drag.b) / 900) * 900
  return (
    <div className="sched sc-day">
      <div className="sched-row sched-head">
        <span />
        <div className="sched-axis">
          {Array.from({ length: h1 - h0 + 1 }, (_, i) => (
            <i key={i} style={{ left: `${(i / (h1 - h0)) * 100}%` }}>{pad(h0 + i)}</i>
          ))}
        </div>
      </div>
      {groups.map(([floor, rs]) => (
        <div key={floor}>
          {floor && <div className="sched-floor">{floor}</div>}
          {rs.map((r) => {
            const mine = evs.filter((e) => e.room_id === r.id)
            const busy = isToday && mine.some(live)
            return (
              <div className="sched-row" key={r.id}>
                <span className="sched-name">
                  <i className="sc-dot" style={{ background: busy ? 'var(--red)' : 'var(--green)' }} title={busy ? t('Oda dolu') : t('Oda müsait')} />
                  <span>
                    {r.name}
                    {r.capacity ? <small className="muted"> · {r.capacity}</small> : null}
                  </span>
                </span>
                <div
                  className={`sched-lane${canBook ? '' : ' ro'}`}
                  onPointerDown={(e) => {
                    if (!canBook || e.button !== 0 || (e.target as HTMLElement).closest('.sc-ev')) return
                    e.currentTarget.setPointerCapture(e.pointerId)
                    setDrag({ id: r.id, a: at(e), b: at(e) })
                  }}
                  onPointerMove={(e) => drag?.id === r.id && setDrag({ ...drag, b: at(e) })}
                  onPointerUp={() => {
                    if (drag?.id === r.id && lo != null && hi != null) onBook(r, lo, hi - lo >= 900 ? (hi - lo) / 60 : 60)
                    setDrag(null)
                  }}
                  onPointerCancel={() => setDrag(null)}
                >
                  {Array.from({ length: h1 - h0 + 1 }, (_, i) => (
                    <i key={i} className="sched-grid" style={{ left: `${(i / (h1 - h0)) * 100}%` }} />
                  ))}
                  {mine.map((e) => (
                    <button
                      key={e.id}
                      className={`sched-ev sc-ev${live(e) ? ' live' : ''}`}
                      style={{ left: pct(e.starts_at), width: `calc(${pct(e.ends_at)} - ${pct(e.starts_at)})`, background: titleColor(e) }}
                      onClick={() => onEdit(e)}
                      title={evTip(e, r)}
                    >
                      <b>{e.title}</b>
                      <small>{fmtTime(e.starts_at)}–{fmtTime(e.ends_at)}</small>
                    </button>
                  ))}
                  {drag?.id === r.id && lo != null && hi != null && hi > lo && <div className="sc-sel" style={{ left: pct(lo), width: `calc(${pct(hi)} - ${pct(lo)})` }}>{t('{m} dk', { m: (hi - lo) / 60 })}</div>}
                  {isToday && now >= from + h0 * 3600 && now <= from + h1 * 3600 && <i className="sched-now" style={{ left: pct(now) }} />}
                </div>
              </div>
            )
          })}
        </div>
      ))}
    </div>
  )
}

/* ---------- week: 7 columns ---------- */

const HH = 46

function WeekView({ evs, from, now, canBook, color, rooms, shown, live, onEdit, onBook, onDay }: { evs: SchedEv[]; from: number; now: number; canBook: boolean; color: (e: SchedEv) => string; rooms: Map<number, Room>; shown: Room[]; live: (e: SchedEv) => boolean; onEdit: (e: SchedEv) => void; onBook: BookFn; onDay: (d: Date) => void }) {
  const mon = new Date(from * 1000)
  const days = Array.from({ length: 7 }, (_, i) => addDays(mon, i))
  const [h0, h1] = useMemo(() => hourSpan(evs, from, sec(addDays(mon, 7))), [evs, from])
  const wd = WEEKDAYS()
  return (
    <div className="sc-week">
      <div className="sc-wk-head">
        <span />
        {days.map((d, i) => {
          const today = ymd(d) === ymd(new Date(now * 1000))
          return (
            <button key={i} className={today ? 'today' : ''} onClick={() => onDay(d)}>
              <small>{wd[i]}</small>
              <b>{d.getDate()}</b>
            </button>
          )
        })}
      </div>
      <div className="sc-wk-body" style={{ height: (h1 - h0) * HH }}>
        <div className="sc-wk-hours">
          {Array.from({ length: h1 - h0 }, (_, i) => (
            <i key={i} style={{ top: i * HH }}>{pad(h0 + i)}:00</i>
          ))}
        </div>
        {days.map((d) => {
          const [a, b] = [sec(d), sec(addDays(d, 1))]
          const mine = evs.filter((e) => e.starts_at < b && e.ends_at > a)
          const top = (s: number) => ((Math.min(Math.max(s, a), b) - a) / 3600 - h0) * HH
          return (
            <div
              key={ymd(d)}
              className={`sc-wk-col${canBook ? '' : ' ro'}`}
              onClick={(e) => {
                if ((e.target as HTMLElement).closest('.sc-ev')) return
                const y = e.clientY - e.currentTarget.getBoundingClientRect().top
                onBook(shown[0], a + Math.floor(((y / HH + h0) * 3600) / 900) * 900)
              }}
            >
              {Array.from({ length: h1 - h0 }, (_, i) => (
                <i key={i} className="sc-wk-line" style={{ top: i * HH }} />
              ))}
              {layout(mine).map(({ e, col, cols }) => (
                <button
                  key={e.id}
                  className={`sc-ev${live(e) ? ' live' : ''}`}
                  style={{ top: top(e.starts_at), height: Math.max(top(e.ends_at) - top(e.starts_at), 18), left: `calc(${(col / cols) * 100}% + 1px)`, width: `calc(${100 / cols}% - 2px)`, background: color(e) }}
                  onClick={() => onEdit(e)}
                  title={evTip(e, rooms.get(e.room_id))}
                >
                  <b>{e.title}</b>
                  <small>{fmtTime(e.starts_at)}{shown.length > 1 ? ` · ${rooms.get(e.room_id)?.name ?? ''}` : ''}</small>
                </button>
              ))}
              {now >= a && now < b && <i className="sched-now sc-wk-now" style={{ top: top(now) }} />}
            </div>
          )
        })}
      </div>
      {evs.length === 0 && <Empty text={t('Bu dönemde toplantı yok')} />}
    </div>
  )
}

/* ---------- month: 6x7 ---------- */

function MonthView({ evs, anchor, now, color, live, onEdit, onDay }: { evs: SchedEv[]; anchor: Date; now: number; color: (e: SchedEv) => string; live: (e: SchedEv) => boolean; onEdit: (e: SchedEv) => void; onDay: (d: Date) => void }) {
  const g = mondayOf(new Date(anchor.getFullYear(), anchor.getMonth(), 1))
  const days = Array.from({ length: 42 }, (_, i) => addDays(g, i))
  const today = ymd(new Date(now * 1000))
  const wd = WEEKDAYS()
  return (
    <div className="sc-month">
      {wd.map((w) => (
        <div key={w} className="sc-mo-h">{w}</div>
      ))}
      {days.map((d) => {
        const [a, b] = [sec(d), sec(addDays(d, 1))]
        const mine = evs.filter((e) => e.starts_at < b && e.ends_at > a)
        return (
          <div key={ymd(d)} className={`sc-mo-c${d.getMonth() !== anchor.getMonth() ? ' out' : ''}${ymd(d) === today ? ' today' : ''}`} onClick={() => onDay(d)}>
            <div className="sc-mo-top">
              <b>{d.getDate()}</b>
              {mine.length > 0 && <span className="sc-count">{mine.length}</span>}
            </div>
            {mine.slice(0, 3).map((e) => (
              <button
                key={e.id}
                className={`sc-pill${live(e) ? ' live' : ''}`}
                style={{ background: color(e) }}
                onClick={(ev) => {
                  ev.stopPropagation()
                  onEdit(e)
                }}
                title={evTip(e)}
              >
                {fmtTime(e.starts_at)} {e.title}
              </button>
            ))}
            {mine.length > 3 && <span className="sc-more">{t('+{n} daha', { n: mine.length - 3 })}</span>}
          </div>
        )
      })}
    </div>
  )
}

/* ---------- year: heat-map ---------- */

function YearView({ sums, year, onDay, onMonth }: { sums: Sum[]; year: number; onDay: (d: Date) => void; onMonth: (m: number) => void }) {
  const perDay = useMemo(() => {
    const m = new Map<string, number>()
    for (const s of sums) m.set(s.day, (m.get(s.day) ?? 0) + s.n)
    return m
  }, [sums])
  const max = Math.max(...perDay.values(), 1)
  const today = ymd(new Date())
  const wd = WEEKDAYS()
  return (
    <div className="sc-year">
      {Array.from({ length: 12 }, (_, m) => {
        const first = new Date(year, m, 1)
        const lead = (first.getDay() + 6) % 7
        const len = new Date(year, m + 1, 0).getDate()
        return (
          <div className="sc-ym" key={m}>
            <button className="sc-ym-t" onClick={() => onMonth(m)}>{fmtDay(first, { month: 'long' })}</button>
            <div className="sc-ym-g">
              {wd.map((w) => (
                <small key={w}>{w[0]}</small>
              ))}
              {Array.from({ length: lead }, (_, i) => (
                <span key={`l${i}`} />
              ))}
              {Array.from({ length: len }, (_, i) => {
                const d = new Date(year, m, i + 1)
                const n = perDay.get(ymd(d)) ?? 0
                return (
                  <button
                    key={i}
                    className={`sc-hm l${n ? Math.ceil((n / max) * 4) : 0}${ymd(d) === today ? ' today' : ''}`}
                    onClick={() => onDay(d)}
                    title={`${fmtDay(d, { day: 'numeric', month: 'long' })} · ${t('{n} toplantı', { n })}`}
                  >
                    {i + 1}
                  </button>
                )
              })}
            </div>
          </div>
        )
      })}
      <div className="sc-scale">
        {t('Az')} {[0, 1, 2, 3, 4].map((l) => <i key={l} className={`sc-hm l${l}`} />)} {t('Çok')}
      </div>
    </div>
  )
}

/* ---------- agenda ---------- */

function AgendaView({ evs, anchor, rooms, color, live, onEdit }: { evs: SchedEv[]; anchor: Date; rooms: Map<number, Room>; color: (e: SchedEv) => string; live: (e: SchedEv) => boolean; onEdit: (e: SchedEv) => void }) {
  const days = Array.from({ length: 30 }, (_, i) => addDays(anchor, i))
    .map((d) => ({ d, list: evs.filter((e) => e.starts_at < sec(addDays(d, 1)) && e.ends_at > sec(d)) }))
    .filter((x) => x.list.length)
  if (!days.length) return <Empty text={t('Bu dönemde toplantı yok')} />
  return (
    <div className="sc-agenda">
      {days.map(({ d, list }) => (
        <section key={ymd(d)}>
          <h3>
            {fmtDay(d, { weekday: 'long', day: 'numeric', month: 'long' })}
            <span className="sc-count">{list.length}</span>
          </h3>
          {list.map((e) => (
            <button key={e.id} className={`sc-ag-row${live(e) ? ' live' : ''}`} onClick={() => onEdit(e)}>
              <i style={{ background: color(e) }} />
              <time>{fmtTime(e.starts_at)}–{fmtTime(e.ends_at)}</time>
              <b>{e.title}</b>
              <span className="muted">{rooms.get(e.room_id)?.name}</span>
              <span className="muted">{e.organizer ?? ''}</span>
            </button>
          ))}
        </section>
      ))}
    </div>
  )
}

/* ---------- quick booking ---------- */

const DURATIONS = [15, 30, 45, 60, 90, 120]

/** Book a gap in two taps: title, length, optional repeat. */
function QuickBook({ rooms, room, at, mins: m0, data, onClose }: { rooms: Room[]; room: Room; at: number; mins: number; data: Data; onClose: () => void }) {
  const d = new Date(at * 1000)
  const [roomId, setRoomId] = useState(room.id)
  const [title, setTitle] = useState('')
  const [organizer, setOrganizer] = useState('')
  const [date, setDate] = useState(ymd(d))
  const [time, setTime] = useState(`${pad(d.getHours())}:${pad(d.getMinutes())}`)
  const [mins, setMins] = useState(m0)
  const [repeat, setRepeat] = useState<'' | 'day' | 'week'>('')
  const [count, setCount] = useState(4)
  const [busy, setBusy] = useState(false)
  const [err, setErr] = useState('')
  const ref = useRef<HTMLInputElement>(null)
  useEffect(() => ref.current?.focus(), [])
  const durations = [...new Set([...DURATIONS, m0])].sort((a, b) => a - b)

  const submit = async (e: React.FormEvent) => {
    e.preventDefault()
    const start = unix(date, time)
    if (!Number.isFinite(start)) return setErr(t('Tarih ve saatleri doldurun'))
    setBusy(true)
    setErr('')
    const n = repeat ? Math.min(Math.max(count, 2), 30) : 1
    let ok = 0
    let skipped = 0
    for (let i = 0; i < n; i++) {
      const s = new Date(start * 1000)
      s.setDate(s.getDate() + i * (repeat === 'week' ? 7 : 1)) // local calendar days: stays at the same wall time across DST
      const st = Math.floor(s.getTime() / 1000)
      try {
        await api(`/api/rooms/${roomId}/events`, { body: { title, organizer: organizer || null, starts_at: st, ends_at: st + mins * 60 } })
        ok++
      } catch (e) {
        if (n === 1) {
          setErr(e instanceof ApiError ? e.message : t('Eklenemedi'))
          setBusy(false)
          return
        }
        skipped++
      }
    }
    data.reload()
    if (skipped) data.toast(t('{n} oluşturuldu, {m} çakıştığı için atlandı', { n: ok, m: skipped }))
    onClose()
  }

  return (
    <Sheet title={t('Rezervasyon')} onClose={onClose}>
      <form onSubmit={submit}>
        {rooms.length > 1 ? (
          <select className="popup sc-room-pick" value={roomId} aria-label={t('Oda')} onChange={(e) => setRoomId(Number(e.target.value))}>
            {rooms.map((r) => (
              <option key={r.id} value={r.id}>{r.name}</option>
            ))}
          </select>
        ) : (
          <h2 className="sheet-title">{room.name}</h2>
        )}
        <div className="group">
          <label className="row">
            <span>{t('Başlık')}</span>
            <input ref={ref} className="inline-input" value={title} onChange={(e) => setTitle(e.target.value)} maxLength={80} required />
          </label>
          <label className="row">
            <span>{t('Düzenleyen')}</span>
            <input className="inline-input" placeholder={t('İsteğe bağlı')} value={organizer} onChange={(e) => setOrganizer(e.target.value)} maxLength={80} />
          </label>
          <div className="row">
            <span>{t('Başlangıç')}</span>
            <span className="split">
              <input type="date" className="chip-input" value={date} onChange={(e) => setDate(e.target.value)} required />
              <input type="time" step={900} className="chip-input" value={time} onChange={(e) => setTime(e.target.value)} required />
            </span>
          </div>
          <div className="row">
            <span>{t('Süre')}</span>
            <span className="split">
              {durations.map((m) => (
                <button key={m} type="button" className={`pill${mins === m ? ' on' : ''}`} onClick={() => setMins(m)}>
                  {m < 60 || m % 60 ? t('{m} dk', { m }) : t('{h} sa', { h: m / 60 })}
                </button>
              ))}
            </span>
          </div>
          <div className="row">
            <span>{t('Tekrar')}</span>
            <span className="split">
              <select className="popup" value={repeat} onChange={(e) => setRepeat(e.target.value as '' | 'day' | 'week')}>
                <option value="">{t('Tekrarlama')}</option>
                <option value="day">{t('Her gün')}</option>
                <option value="week">{t('Her hafta')}</option>
              </select>
              {repeat && <input className="chip-input slot-min" inputMode="numeric" aria-label={t('Kez')} value={count} onChange={(e) => setCount(Number(e.target.value.replace(/\D/g, '')) || 0)} />}
              {repeat && <span className="muted">{t('kez')}</span>}
            </span>
          </div>
        </div>
        <div className="auth-err center">{err}</div>
        <div className="sheet-actions">
          <button type="button" className="btn" onClick={onClose}>{t('Vazgeç')}</button>
          <button className="btn primary" disabled={busy || !title.trim()}>{t('Rezerve et')}</button>
        </div>
      </form>
    </Sheet>
  )
}
