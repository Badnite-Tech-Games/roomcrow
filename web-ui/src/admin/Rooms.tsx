import { useEffect, useRef, useState } from 'react'
import { Plus, Trash2, Users } from 'lucide-react'
import { api, fmtDay, fmtTime, type Branding, type Ev, type Look } from '../api'
import { AppearanceEditor } from './Appearance'
import { EventSheet } from './EventSheet'
import { NoticePicker, WayEditor } from './NoticePicker'
import { t } from '../i18n'
import type { Data } from './Admin'

const pad = (n: number) => String(n).padStart(2, '0')
const today = () => {
  const d = new Date()
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
}
/** Local date + "HH:MM" to unix seconds. */
const toUnix = (date: string, time: string) => Math.floor(new Date(`${date}T${time}`).getTime() / 1000)

export function RoomsPage({ data }: { data: Data }) {
  const [sel, setSel] = useState<number | null>(null)
  const [newName, setNewName] = useState('')
  const room = data.rooms.find((r) => r.id === sel) ?? data.rooms[0]

  const create = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!newName.trim()) return
    try {
      const r = await api('/api/rooms', { body: { name: newName } })
      setNewName('')
      setSel(r.id)
      data.reload()
    } catch (e) {
      data.toast(e instanceof Error ? e.message : t('Eklenemedi'))
    }
  }

  return (
    <main className="main">
      <header className="toolbar">
        <h1>{t('Odalar')}</h1>
      </header>
      <div className="rooms-layout">
        <div>
          <div className="group">
            {data.rooms.map((r) => {
              const screens = data.devices.filter((d) => d.room_id === r.id).length
              return (
                <button key={r.id} className={`row button${room?.id === r.id ? ' picked' : ''}`} onClick={() => setSel(r.id)}>
                  <span>{r.name}</span>
                  <span className="muted">{screens ? t('{n} ekran', { n: screens }) : '—'}</span>
                </button>
              )
            })}
            <form className="row" onSubmit={create}>
              <Plus size={16} className="muted" />
              <input className="inline-input left" placeholder={t('Yeni oda')} value={newName} onChange={(e) => setNewName(e.target.value)} />
            </form>
          </div>
        </div>
        {room ? <RoomDetail key={room.id} roomId={room.id} data={data} /> : <p className="muted">{t('Soldan ilk odanızı ekleyin.')}</p>}
      </div>
    </main>
  )
}

function RoomDetail({ roomId, data }: { roomId: number; data: Data }) {
  const room = data.rooms.find((r) => r.id === roomId)!
  const [name, setName] = useState(room.name)
  const [cap, setCap] = useState(room.capacity?.toString() ?? '')
  const [floor, setFloor] = useState(room.floor ?? '')
  useEffect(() => setName(room.name), [room.name])
  useEffect(() => setCap(room.capacity?.toString() ?? ''), [room.capacity])
  useEffect(() => setFloor(room.floor ?? ''), [room.floor])
  const [events, setEvents] = useState<Ev[]>([])
  const [form, setForm] = useState({ title: '', date: today(), start: '', end: '' })
  const [confirmDelete, setConfirmDelete] = useState(false)
  const [editing, setEditing] = useState<Ev | null>(null)

  useEffect(() => {
    api<Ev[]>(`/api/rooms/${roomId}/events`).then(setEvents).catch((e) => data.toast(e.message))
  }, [roomId, data.tick])

  const saveRoom = (extra: object = {}) =>
    api(`/api/rooms/${roomId}`, { method: 'PATCH', body: { name, capacity: cap ? Number(cap) : null, floor: floor.trim() || null, ...extra } })
      .then(data.reload)
      .catch((e) => data.toast(e.message))

  const addEvent = async (e: React.FormEvent) => {
    e.preventDefault()
    const starts_at = toUnix(form.date, form.start)
    const ends_at = toUnix(form.date, form.end)
    if (!Number.isFinite(starts_at) || !Number.isFinite(ends_at)) return data.toast(t('Tarih ve saatleri doldurun'))
    try {
      await api(`/api/rooms/${roomId}/events`, {
        body: { title: form.title, starts_at, ends_at },
      })
      setForm((f) => ({ ...f, title: '', start: '', end: '' }))
      data.reload()
    } catch (e) {
      data.toast(e instanceof Error ? e.message : t('Eklenemedi'))
    }
  }

  // Group by local day for the agenda.
  const days = new Map<string, Ev[]>()
  for (const ev of events) {
    const k = fmtDay(ev.starts_at)
    days.set(k, [...(days.get(k) ?? []), ev])
  }

  return (
    <div className="room-detail">
      <div className="group">
        <label className="row">
          <span>{t('Ad')}</span>
          <input className="inline-input" value={name} onChange={(e) => setName(e.target.value)} onBlur={() => name.trim() && name !== room.name && saveRoom()} />
        </label>
        <label className="row">
          <span>
            <Users size={15} className="muted" /> {t('Kapasite')}
          </span>
          <input
            className="inline-input"
            inputMode="numeric"
            placeholder="—"
            value={cap}
            onChange={(e) => setCap(e.target.value.replace(/\D/g, ''))}
            onBlur={() => cap !== (room.capacity?.toString() ?? '') && saveRoom()}
          />
        </label>
        <label className="row">
          <span>{t('Kat / bina')}</span>
          <input className="inline-input" placeholder={t('İsteğe bağlı')} value={floor} onChange={(e) => setFloor(e.target.value)} onBlur={() => floor.trim() !== (room.floor ?? '') && saveRoom()} />
        </label>
      </div>

      <h3 className="group-title">{t('Yön tabelası')}</h3>
      <div className="group">
        <WayEditor value={room.wayfinding ?? []} onChange={(wayfinding) => saveRoom({ wayfinding })} />
      </div>
      <p className="group-foot">{t('Kapı ekranında yön okları olarak görünür. En fazla 6.')}</p>

      <h3 className="group-title">{t('Varsayılan duyurular')}</h3>
      <div className="group">
        <NoticePicker value={room.default_notices ?? []} onChange={(default_notices) => saveRoom({ default_notices })} />
      </div>
      <p className="group-foot">{t('Bu odadaki her toplantıda, toplantının kendi duyurularına ek olarak gösterilir.')}</p>

      <h3 className="group-title">{t('Takvim')}</h3>
      <form className="group event-form" onSubmit={addEvent}>
        <input className="inline-input left" placeholder={t('Toplantı başlığı')} value={form.title} onChange={(e) => setForm({ ...form, title: e.target.value })} required />
        <input type="date" className="chip-input" value={form.date} onChange={(e) => setForm({ ...form, date: e.target.value })} required />
        <input type="time" className="chip-input" value={form.start} onChange={(e) => setForm({ ...form, start: e.target.value })} required />
        <span className="muted">–</span>
        <input type="time" className="chip-input" value={form.end} onChange={(e) => setForm({ ...form, end: e.target.value })} required />
        <button className="btn primary small">{t('Ekle')}</button>
      </form>

      {events.length === 0 && <p className="group-foot">{t('Yaklaşan toplantı yok.')}</p>}
      {[...days].map(([day, evs]) => (
        <section key={day}>
          <h4 className="day-head">{day}</h4>
          <div className="group">
            {evs.map((ev) => (
              <div key={ev.id} className="row agenda">
                <span className="agenda-time">
                  {fmtTime(ev.starts_at)}
                  <small>{fmtTime(ev.ends_at)}</small>
                </span>
                <button className="agenda-title" onClick={() => setEditing(ev)}>
                  {ev.title}
                  {!!(ev.organizer || ev.agenda?.length) && (
                    <small className="muted">
                      {[ev.organizer, ev.agenda?.length ? t('{n} konuşmacı', { n: ev.agenda.length }) : null].filter(Boolean).join(' · ')}
                    </small>
                  )}
                </button>
                <button
                  className="icon-btn"
                  aria-label={t('Sil')}
                  onClick={() =>
                    api(`/api/events/${ev.id}`, { method: 'DELETE' })
                      .then(data.reload)
                      .catch((e) => data.toast(e.message))
                  }
                >
                  <Trash2 size={15} />
                </button>
              </div>
            ))}
          </div>
        </section>
      ))}

      <RoomLook roomId={roomId} data={data} />

      {editing && <EventSheet ev={editing} data={data} onClose={() => setEditing(null)} />}

      <div className="group">
        {confirmDelete ? (
          <div className="row">
            <span className="muted">{t('Oda ve tüm toplantıları silinecek.')}</span>
            <span className="split">
              <button className="btn small" onClick={() => setConfirmDelete(false)}>
                {t('Vazgeç')}
              </button>
              <button className="btn small destructive" onClick={() =>
                  api(`/api/rooms/${roomId}`, { method: 'DELETE' })
                    .then(data.reload)
                    .catch((e) => data.toast(e.message))
                }>
                {t('Sil')}
              </button>
            </span>
          </div>
        ) : (
          <button className="row button danger" onClick={() => setConfirmDelete(true)}>
            {t('Odayı sil')}
          </button>
        )}
      </div>
    </div>
  )
}

/** This room's own appearance, or the general one when the switch is on. */
function RoomLook({ roomId, data }: { roomId: number; data: Data }) {
  const [look, setLook] = useState<{ own: Look | null; general: Look } | null>(null)
  const [branding, setBranding] = useState<Branding>()
  useEffect(() => {
    // Ignore answers for a room the admin has already left.
    let live = true
    setLook(null)
    api(`/api/rooms/${roomId}/look`)
      .then((l) => live && setLook(l))
      .catch((e) => data.toast(e.message))
    api('/api/settings')
      .then((c) => live && setBranding({ company: c.company, logo: c.logo, logo_mono: c.logo_mono, weather: null }))
      .catch(() => {})
    return () => {
      live = false
    }
  }, [roomId]) // eslint-disable-line react-hooks/exhaustive-deps

  // Once the room follows the general look again, a late edit from the closing editor must not bring its own look back.
  const inherit = useRef(false)
  const put = (own: Look | null) => {
    inherit.current = own === null
    return api(`/api/rooms/${roomId}/look`, { method: 'PUT', body: own })
      .then(setLook)
      .catch((e) => data.toast(e.message))
  }

  if (!look) return null
  return (
    <>
      <h3 className="group-title">{t('Görünüm')}</h3>
      <div className="group">
        <label className="row">
          <span>{t('Genel görünümü kullan')}</span>
          <input type="checkbox" className="switch" checked={!look.own} onChange={(e) => put(e.target.checked ? null : look.general)} />
        </label>
      </div>
      {look.own ? (
        <AppearanceEditor key={roomId} value={look.own} toast={data.toast} branding={branding} onSave={(l) => !inherit.current && put(l)} />
      ) : (
        <p className="group-foot">{t('Bu odanın ekranları Ayarlar sayfasındaki görünümü kullanır.')}</p>
      )}
    </>
  )
}
