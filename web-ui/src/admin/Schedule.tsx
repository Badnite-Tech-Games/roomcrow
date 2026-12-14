import { useEffect, useMemo, useRef, useState } from 'react'
import { ChevronLeft, ChevronRight } from 'lucide-react'
import { api, ApiError, fmtTime, type Room, type SchedEv } from '../api'
import { locale, t } from '../i18n'
import { EventSheet } from './EventSheet'
import { Sheet } from './Devices'
import type { Data } from './Admin'

const pad = (n: number) => String(n).padStart(2, '0')
const ymd = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
const dayStart = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() / 1000
const unix = (date: string, time: string) => Math.floor(new Date(`${date}T${time}`).getTime() / 1000)

/** Every room on one day, side by side: see what is free, click a gap to book, click a meeting to edit. */
export function SchedulePage({ data }: { data: Data }) {
  const [day, setDay] = useState(() => new Date())
  const [events, setEvents] = useState<SchedEv[]>([])
  const [now, setNow] = useState(Date.now() / 1000)
  const [edit, setEdit] = useState<SchedEv | null>(null)
  const [book, setBook] = useState<{ room: Room; at: number } | null>(null)
  const from = dayStart(day)
  const to = from + 86400

  useEffect(() => {
    api<SchedEv[]>(`/api/schedule?from=${from}&to=${to}`).then(setEvents).catch((e) => data.toast(e.message))
  }, [from, to, data.tick])
  useEffect(() => {
    const i = setInterval(() => setNow(Date.now() / 1000), 30000)
    return () => clearInterval(i)
  }, [])

  // Visible hours: 07-20 by default, widened to fit meetings outside them.
  const [h0, h1] = useMemo(() => {
    let a = 7
    let b = 20
    for (const e of events) {
      a = Math.min(a, Math.floor(Math.max(e.starts_at, from) / 3600 - from / 3600))
      b = Math.max(b, Math.ceil(Math.min(e.ends_at, to) / 3600 - from / 3600))
    }
    return [Math.max(0, a), Math.min(24, b)]
  }, [events, from, to])
  const span = (h1 - h0) * 3600
  const x = (sec: number) => `${(Math.min(Math.max((sec - from - h0 * 3600) / span, 0), 1) * 100).toFixed(3)}%`
  const isToday = now >= from && now < to

  const groups = useMemo(() => {
    const m = new Map<string, Room[]>()
    for (const r of data.rooms) m.set(r.floor ?? '', [...(m.get(r.floor ?? '') ?? []), r])
    return [...m]
  }, [data.rooms])

  const move = (n: number) => setDay((d) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n))
  const freeNow = data.rooms.filter((r) => !events.some((e) => e.room_id === r.id && e.starts_at <= now && e.ends_at > now))

  const click = (r: Room, e: React.MouseEvent<HTMLDivElement>) => {
    const box = e.currentTarget.getBoundingClientRect()
    const raw = from + h0 * 3600 + ((e.clientX - box.left) / box.width) * span
    const at = Math.floor(raw / 900) * 900 // snap to 15 minutes
    setBook({ room: r, at })
  }

  return (
    <main className="main">
      <header className="toolbar">
        <div>
          <h1>{t('Program')}</h1>
          <p className="muted">
            {isToday ? t('Şu an boş: {n} / {m} oda', { n: freeNow.length, m: data.rooms.length }) : day.toLocaleDateString(locale(), { weekday: 'long', day: 'numeric', month: 'long' })}
          </p>
        </div>
        <div className="toolbar-actions">
          <button className="icon-btn" aria-label={t('Önceki gün')} onClick={() => move(-1)}>
            <ChevronLeft size={18} />
          </button>
          <input type="date" className="chip-input" value={ymd(day)} onChange={(e) => e.target.value && setDay(new Date(`${e.target.value}T12:00`))} />
          <button className="btn" onClick={() => setDay(new Date())}>
            {t('Bugün')}
          </button>
          <button className="icon-btn" aria-label={t('Sonraki gün')} onClick={() => move(1)}>
            <ChevronRight size={18} />
          </button>
        </div>
      </header>

      {data.rooms.length === 0 ? (
        <p className="muted pad-page">{t('Önce Odalar sayfasından bir oda ekleyin.')}</p>
      ) : (
        <div className="content">
          <div className="sched">
            <div className="sched-row sched-head">
              <span />
              <div className="sched-axis">
                {Array.from({ length: h1 - h0 + 1 }, (_, i) => (
                  <i key={i} style={{ left: `${(i / (h1 - h0)) * 100}%` }}>
                    {pad(h0 + i)}
                  </i>
                ))}
              </div>
            </div>
            {groups.map(([floor, rooms]) => (
              <div key={floor}>
                {floor && <div className="sched-floor">{floor}</div>}
                {rooms.map((r) => {
                  const mine = events.filter((e) => e.room_id === r.id)
                  const busy = isToday && mine.some((e) => e.starts_at <= now && e.ends_at > now)
                  return (
                    <div className="sched-row" key={r.id}>
                      <span className="sched-name">
                        <i className={`status-dot${busy ? '' : ' on'}`} style={busy ? { background: 'var(--red)' } : undefined} />
                        <span>
                          {r.name}
                          {r.capacity ? <small className="muted"> · {r.capacity}</small> : null}
                        </span>
                      </span>
                      <div className="sched-lane" onClick={(e) => click(r, e)} title={t('Rezervasyon için boş bir yere tıklayın')}>
                        {Array.from({ length: h1 - h0 + 1 }, (_, i) => (
                          <i key={i} className="sched-grid" style={{ left: `${(i / (h1 - h0)) * 100}%` }} />
                        ))}
                        {mine.map((e) => (
                          <button
                            key={e.id}
                            className={`sched-ev${isToday && e.starts_at <= now && e.ends_at > now ? ' live' : ''}`}
                            style={{ left: x(e.starts_at), width: `calc(${x(e.ends_at)} - ${x(e.starts_at)})` }}
                            onClick={(ev) => {
                              ev.stopPropagation()
                              setEdit(e)
                            }}
                            title={`${e.title} · ${fmtTime(e.starts_at)}–${fmtTime(e.ends_at)}`}
                          >
                            <b>{e.title}</b>
                            <small>
                              {fmtTime(e.starts_at)}–{fmtTime(e.ends_at)}
                            </small>
                          </button>
                        ))}
                        {isToday && now >= from + h0 * 3600 && now <= from + h1 * 3600 && <i className="sched-now" style={{ left: x(now) }} />}
                      </div>
                    </div>
                  )
                })}
              </div>
            ))}
          </div>
        </div>
      )}

      {edit && <EventSheet ev={edit} data={data} onClose={() => setEdit(null)} />}
      {book && <QuickBook room={book.room} at={book.at} data={data} onClose={() => setBook(null)} />}
    </main>
  )
}

const DURATIONS = [15, 30, 45, 60, 90, 120]

/** Book a gap in two taps: title, length, optional repeat. */
function QuickBook({ room, at, data, onClose }: { room: Room; at: number; data: Data; onClose: () => void }) {
  const d = new Date(at * 1000)
  const [title, setTitle] = useState('')
  const [organizer, setOrganizer] = useState('')
  const [date, setDate] = useState(ymd(d))
  const [time, setTime] = useState(`${pad(d.getHours())}:${pad(d.getMinutes())}`)
  const [mins, setMins] = useState(60)
  const [repeat, setRepeat] = useState<'' | 'day' | 'week'>('')
  const [count, setCount] = useState(4)
  const [busy, setBusy] = useState(false)
  const [err, setErr] = useState('')
  const ref = useRef<HTMLInputElement>(null)
  useEffect(() => ref.current?.focus(), [])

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
      const s = new Date((start + 0) * 1000)
      s.setDate(s.getDate() + i * (repeat === 'week' ? 7 : 1)) // local calendar days: stays at the same wall time across DST
      const st = Math.floor(s.getTime() / 1000)
      try {
        await api(`/api/rooms/${room.id}/events`, { body: { title, organizer: organizer || null, starts_at: st, ends_at: st + mins * 60 } })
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
        <h2 className="sheet-title">{room.name}</h2>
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
              {DURATIONS.map((m) => (
                <button key={m} type="button" className={`pill${mins === m ? ' on' : ''}`} onClick={() => setMins(m)}>
                  {m < 60 ? `${m} ${t('dk')}` : `${m / 60} ${t('sa')}`}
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
              {repeat && (
                <input className="chip-input slot-min" inputMode="numeric" aria-label={t('Kez')} value={count} onChange={(e) => setCount(Number(e.target.value.replace(/\D/g, '')) || 0)} />
              )}
              {repeat && <span className="muted">{t('kez')}</span>}
            </span>
          </div>
        </div>
        <div className="auth-err center">{err}</div>
        <div className="sheet-actions">
          <button type="button" className="btn" onClick={onClose}>
            {t('Vazgeç')}
          </button>
          <button className="btn primary" disabled={busy || !title.trim()}>
            {t('Rezerve et')}
          </button>
        </div>
      </form>
    </Sheet>
  )
}
