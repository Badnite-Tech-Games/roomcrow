import { useRef, useState } from 'react'
import { Plus, X } from 'lucide-react'
import { api, ApiError, type Ev, type Slot } from '../api'
import { t } from '../i18n'
import { Sheet } from './Devices'
import { IMAGE_TYPES, uploadImage } from './image'
import type { Data } from './Admin'

const pad = (n: number) => String(n).padStart(2, '0')
const dateOf = (s: number) => {
  const d = new Date(s * 1000)
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
}
const timeOf = (s: number) => {
  const d = new Date(s * 1000)
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`
}
const toUnix = (date: string, time: string) => Math.floor(new Date(`${date}T${time}`).getTime() / 1000)

/** Full meeting editor: details, optional logo, speakers that take turns by the clock. */
export function EventSheet({ ev, data, onClose }: { ev: Ev; data: Data; onClose: () => void }) {
  const [f, setF] = useState({
    title: ev.title,
    organizer: ev.organizer ?? '',
    date: dateOf(ev.starts_at),
    start: timeOf(ev.starts_at),
    end: timeOf(ev.ends_at),
  })
  const [logo, setLogo] = useState<number | null>(ev.logo ?? null)
  const [slots, setSlots] = useState<Slot[]>(ev.agenda ?? [])
  const [busy, setBusy] = useState(false)
  const [err, setErr] = useState('')
  const fileRef = useRef<HTMLInputElement>(null)

  // Untouched times keep their exact seconds (door bookings start mid-minute).
  const same = f.date === dateOf(ev.starts_at) && f.start === timeOf(ev.starts_at) && f.end === timeOf(ev.ends_at)
  const nextDay = (d: string) => {
    const x = new Date(`${d}T12:00`)
    x.setDate(x.getDate() + 1)
    return dateOf(x.getTime() / 1000)
  }
  const starts = same ? ev.starts_at : toUnix(f.date, f.start)
  // An end at or before the start means the meeting runs past midnight.
  const ends = same ? ev.ends_at : toUnix(f.end <= f.start ? nextDay(f.date) : f.date, f.end)
  const length = Number.isFinite(starts) && Number.isFinite(ends) ? Math.round((ends - starts) / 60) : 0
  const planned = slots.reduce((n, s) => n + (s.m || 0), 0)
  const setSlot = (i: number, patch: Partial<Slot>) => setSlots((l) => l.map((s, j) => (j === i ? { ...s, ...patch } : s)))

  const save = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!Number.isFinite(starts) || !Number.isFinite(ends)) return setErr(t('Tarih ve saatleri doldurun'))
    setBusy(true)
    setErr('')
    try {
      const agenda = slots.filter((s) => s.who.trim()).map((s) => ({ m: s.m, who: s.who, topic: s.topic || null }))
      await api(`/api/events/${ev.id}`, {
        method: 'PATCH',
        body: { title: f.title, organizer: f.organizer || null, starts_at: starts, ends_at: ends, logo, agenda },
      })
      data.reload()
      onClose()
    } catch (e) {
      setErr(e instanceof ApiError ? e.message : t('Kaydedilemedi'))
    } finally {
      setBusy(false)
    }
  }

  const pickLogo = async (file: File) => {
    setBusy(true)
    try {
      setLogo(await uploadImage(file, 'logo'))
    } catch (e) {
      setErr(e instanceof Error ? e.message : t('Yüklenemedi'))
    } finally {
      setBusy(false)
    }
  }

  return (
    <Sheet title={t('Toplantı')} onClose={onClose}>
      <form onSubmit={save} className="event-sheet">
        <h2 className="sheet-title">{t('Toplantı')}</h2>
        <div className="group">
          <label className="row">
            <span>{t('Başlık')}</span>
            <input className="inline-input" value={f.title} onChange={(e) => setF({ ...f, title: e.target.value })} required maxLength={80} />
          </label>
          <label className="row">
            <span>{t('Düzenleyen')}</span>
            <input className="inline-input" placeholder={t('İsteğe bağlı')} value={f.organizer} onChange={(e) => setF({ ...f, organizer: e.target.value })} maxLength={80} />
          </label>
          <div className="row">
            <span>{t('Zaman')}</span>
            <span className="split">
              <input type="date" className="chip-input" value={f.date} onChange={(e) => setF({ ...f, date: e.target.value })} required />
              <input type="time" className="chip-input" value={f.start} onChange={(e) => setF({ ...f, start: e.target.value })} required />
              <span className="muted">–</span>
              <input type="time" className="chip-input" value={f.end} onChange={(e) => setF({ ...f, end: e.target.value })} required />
            </span>
          </div>
          <div className="row">
            <span>{t('Logo')}</span>
            {logo && (
              <span className="logo-preview">
                <img src={`/api/assets/${logo}`} alt="" />
              </span>
            )}
            <input
              ref={fileRef}
              type="file"
              hidden
              accept={IMAGE_TYPES}
              onChange={(e) => {
                const file = e.target.files?.[0]
                if (file) pickLogo(file)
                e.target.value = ''
              }}
            />
            {logo && (
              <button type="button" className="btn small" onClick={() => setLogo(null)}>
                {t('Kaldır')}
              </button>
            )}
            <button type="button" className="btn small" disabled={busy} onClick={() => fileRef.current?.click()}>
              {logo ? t('Değiştir') : t('Yükle')}
            </button>
          </div>
        </div>
        <p className="group-foot">{t('Logo, ekranda toplantı adının üstünde görünür. Örneğin toplantıyı yapan firmanın logosu.')}</p>

        <h3 className="group-title">{t('Konuşmacılar')}</h3>
        <div className="group">
          {slots.map((s, i) => (
            <div key={i} className="row slot-row">
              <input
                className="chip-input slot-min"
                inputMode="numeric"
                aria-label={t('Dakika')}
                value={s.m || ''}
                onChange={(e) => setSlot(i, { m: Number(e.target.value.replace(/\D/g, '')) || 0 })}
              />
              <span className="muted">{t('dk')}</span>
              <input className="inline-input left" placeholder={t('Kişi')} value={s.who} maxLength={80} onChange={(e) => setSlot(i, { who: e.target.value })} />
              <input className="inline-input left" placeholder={t('Konu (isteğe bağlı)')} value={s.topic ?? ''} maxLength={80} onChange={(e) => setSlot(i, { topic: e.target.value })} />
              <button type="button" className="icon-btn" aria-label={t('Sil')} onClick={() => setSlots((l) => l.filter((_, j) => j !== i))}>
                <X size={14} />
              </button>
            </div>
          ))}
          {slots.length < 20 && (
            <button type="button" className="row button" onClick={() => setSlots((l) => [...l, { m: 30, who: '', topic: '' }])}>
              <Plus size={15} /> {t('Konuşmacı ekle')}
            </button>
          )}
        </div>
        <p className="group-foot">
          {slots.length
            ? t('Sırayla, toplantının başından itibaren: {p} / {l} dk planlandı.', { p: planned, l: length })
            : t('Örneğin ilk 30 dakika bir kişi, sonraki 1 saat başka biri. Ekran o an konuşanı gösterir.')}
        </p>

        <div className="auth-err center">{err}</div>
        <div className="sheet-actions">
          <button type="button" className="btn" onClick={onClose}>
            {t('Vazgeç')}
          </button>
          <button className="btn primary" disabled={busy || !f.title.trim()}>
            {t('Kaydet')}
          </button>
        </div>
      </form>
    </Sheet>
  )
}
