import { useCallback, useEffect, useState } from 'react'
import { CalendarSync, FileSpreadsheet, KeyRound, Mail, Send, Webhook } from 'lucide-react'
import { api } from '../api'
import { locale, t } from '../i18n'
import type { Data } from './Admin'
import { Sheet } from './Devices'
import '../integrations.css'

type Feed = { id: number; name: string; email: string | null; has_feed: boolean; feed_host: string | null; last_sync: number | null; last_count: number | null; last_error: string | null }
type Smtp = { configured: boolean; host: string; port: number; security: string; user: string; from: string; accept_invalid: boolean; has_password: boolean }
type Imap = {
  enabled: boolean; configured: boolean; host: string; port: number; security: string; user: string; folder: string; accept_invalid: boolean
  after: string; move_to: string; allowed_domains: string[]; authserv_id: string; has_password: boolean
  status: { last_check: number | null; error: string | null; processed: number }
}
type Hook = { id: number; name: string; kind: string; host: string; has_secret: boolean; events: string[]; enabled: boolean; last: { ts: number; ok: boolean; status: number | null } | null }
type Key = { id: number; name: string; prefix: string; write: boolean; created_at: number; last_used: number | null }
type Sum = { rooms: Feed[]; smtp: Smtp; imap: Imap; hooks: Hook[]; keys: Key[] }
type Sheetname = 'feeds' | 'mail' | 'smtp' | 'hooks' | 'keys' | 'csv' | null

const EVENTS = ['booking.created', 'booking.updated', 'booking.cancelled', 'meeting.started', 'meeting.ended', 'room.busy', 'room.free', 'screen.online', 'screen.offline']
const EV_TR: Record<string, string> = {
  'booking.created': 'Rezervasyon oluşturuldu',
  'booking.updated': 'Rezervasyon değişti',
  'booking.cancelled': 'Rezervasyon iptal edildi',
  'meeting.started': 'Toplantı başladı',
  'meeting.ended': 'Toplantı bitti',
  'room.busy': 'Oda doldu',
  'room.free': 'Oda boşaldı',
  'screen.online': 'Ekran bağlandı',
  'screen.offline': 'Ekran bağlantısı koptu',
}
const when = (ts: number | null) => (ts ? new Date(ts * 1000).toLocaleString(locale(), { dateStyle: 'short', timeStyle: 'short' }) : '—')
const errMsg = (e: unknown) => (e instanceof Error ? e.message : t('Bir hata oluştu'))

function Chip({ ok, children }: { ok: boolean | 'warn'; children: React.ReactNode }) {
  return <span className={`int-chip ${ok === true ? 'on' : ok === 'warn' ? 'warn' : ''}`}>{children}</span>
}

function Card({ icon, title, text, chip, onOpen }: { icon: React.ReactNode; title: string; text: string; chip: React.ReactNode; onOpen: () => void }) {
  return (
    <div className="int-card">
      <div className="int-card-head">
        <span className="int-icon">{icon}</span>
        {chip}
      </div>
      <h3>{title}</h3>
      <p className="muted">{text}</p>
      <button className="btn small" onClick={onOpen}>
        {t('Kur')}
      </button>
    </div>
  )
}

export function IntegrationsPage({ data }: { data: Data }) {
  const [sum, setSum] = useState<Sum | null>(null)
  const [err, setErr] = useState('')
  const [open, setOpen] = useState<Sheetname>(null)
  const load = useCallback(() => api<Sum>('/api/integrations').then((s) => (setSum(s), setErr(''))).catch((e) => setErr(errMsg(e))), [])
  useEffect(() => {
    load()
  }, [load, data.tick])

  if (err && !sum)
    return (
      <main className="main">
        <header className="toolbar">
          <h1>{t('Entegrasyonlar')}</h1>
        </header>
        <div className="content">
          <p className="auth-err">{err}</p>
          <button className="btn" onClick={load}>
            {t('Yeniden dene')}
          </button>
        </div>
      </main>
    )
  if (!sum)
    return (
      <main className="main">
        <header className="toolbar">
          <h1>{t('Entegrasyonlar')}</h1>
        </header>
        <p className="muted int-pad">{t('Yükleniyor…')}</p>
      </main>
    )

  const feeds = sum.rooms.filter((r) => r.has_feed)
  const feedBad = feeds.filter((f) => f.last_error).length
  const addrs = sum.rooms.filter((r) => r.email).length
  const done = () => {
    load()
    data.reload()
  }
  const toast = data.toast

  return (
    <main className="main">
      <header className="toolbar">
        <div>
          <h1>{t('Entegrasyonlar')}</h1>
          <p className="muted">{t('Roomcrow’u takvimlerinize, e-postanıza ve diğer sistemlere bağlayın.')}</p>
        </div>
      </header>
      <div className="int-grid">
        <Card
          icon={<CalendarSync size={20} />}
          title={t('Takvim bağlantısı')}
          text={t('Outlook, Google ya da herhangi bir .ics takvimini bir odaya bağlayın; toplantılar kapı ekranında görünür.')}
          chip={<Chip ok={feeds.length === 0 ? false : feedBad ? 'warn' : true}>{feeds.length === 0 ? t('Kapalı') : feedBad ? t('{n} hata', { n: feedBad }) : t('{n} oda bağlı', { n: feeds.length })}</Chip>}
          onOpen={() => setOpen('feeds')}
        />
        <Card
          icon={<Mail size={20} />}
          title={t('E-posta ile rezervasyon')}
          text={t('Odaya davet gönderilince toplantı otomatik oluşur. Odalara e-posta adresi verin.')}
          chip={<Chip ok={sum.imap.enabled && sum.imap.configured ? (sum.imap.status.error ? 'warn' : true) : false}>{sum.imap.enabled && sum.imap.configured ? (sum.imap.status.error ? t('Hata') : t('Açık')) : t('Kapalı')}</Chip>}
          onOpen={() => setOpen('mail')}
        />
        <Card
          icon={<Send size={20} />}
          title={t('Giden e-posta')}
          text={t('Onay ve yanıt e-postalarını göndermek için posta sunucusu.')}
          chip={<Chip ok={sum.smtp.configured}>{sum.smtp.configured ? t('Ayarlı') : t('Kapalı')}</Chip>}
          onOpen={() => setOpen('smtp')}
        />
        <Card
          icon={<Webhook size={20} />}
          title={t('Web kancaları')}
          text={t('Rezervasyon, toplantı ve ekran olaylarını Slack, Teams ya da kendi sisteminize bildirin.')}
          chip={<Chip ok={sum.hooks.some((h) => h.enabled)}>{sum.hooks.length ? t('{n} uç nokta', { n: sum.hooks.length }) : t('Kapalı')}</Chip>}
          onOpen={() => setOpen('hooks')}
        />
        <Card
          icon={<KeyRound size={20} />}
          title={t('API anahtarları')}
          text={t('Başka sistemlerin odaları okuması ve rezervasyon yapması için anahtarlar.')}
          chip={<Chip ok={sum.keys.length > 0}>{sum.keys.length ? t('{n} anahtar', { n: sum.keys.length }) : t('Kapalı')}</Chip>}
          onOpen={() => setOpen('keys')}
        />
        <Card
          icon={<FileSpreadsheet size={20} />}
          title={t('CSV')}
          text={t('Toplantıları Excel’e aktarın ya da bir dosyadan toplu ekleyin.')}
          chip={<Chip ok={false}>{t('İsteğe bağlı')}</Chip>}
          onOpen={() => setOpen('csv')}
        />
      </div>
      <p className="group-foot int-pad">{t('{n} odanın e-posta adresi var.', { n: addrs })}</p>
      {open === 'feeds' && <FeedsSheet sum={sum} toast={toast} done={done} onClose={() => setOpen(null)} />}
      {open === 'mail' && <MailSheet sum={sum} toast={toast} done={done} onClose={() => setOpen(null)} />}
      {open === 'smtp' && <SmtpSheet smtp={sum.smtp} toast={toast} done={done} onClose={() => setOpen(null)} />}
      {open === 'hooks' && <HooksSheet hooks={sum.hooks} toast={toast} done={done} onClose={() => setOpen(null)} />}
      {open === 'keys' && <KeysSheet keys={sum.keys} toast={toast} done={done} onClose={() => setOpen(null)} />}
      {open === 'csv' && <CsvSheet toast={toast} done={done} onClose={() => setOpen(null)} />}
    </main>
  )
}

type P = { toast: (m: string) => void; done: () => void; onClose: () => void }

// ---------- calendar feeds ----------

function FeedsSheet({ sum, toast, done, onClose }: P & { sum: Sum }) {
  const [urls, setUrls] = useState<Record<number, string>>({})
  const [busy, setBusy] = useState<number | null>(null)
  const save = async (r: Feed) => {
    const u = (urls[r.id] ?? '').trim()
    if (!u) return
    setBusy(r.id)
    try {
      await api(`/api/integrations/rooms/${r.id}`, { method: 'PUT', body: { feed_url: u } })
      setUrls((x) => ({ ...x, [r.id]: '' }))
      done()
    } catch (e) {
      toast(errMsg(e))
    }
    setBusy(null)
  }
  const sync = async (r: Feed) => {
    setBusy(r.id)
    try {
      const res = await api(`/api/integrations/rooms/${r.id}/sync`, { body: {} })
      toast(res.ok ? t('{n} toplantı alındı', { n: res.count }) : t(res.error))
      done()
    } catch (e) {
      toast(errMsg(e))
    }
    setBusy(null)
  }
  const remove = (r: Feed) =>
    api(`/api/integrations/rooms/${r.id}`, { method: 'PUT', body: { feed_url: '' } }).then(done).catch((e) => toast(errMsg(e)))
  return (
    <Sheet title={t('Takvim bağlantısı')} onClose={onClose}>
      <h2 className="sheet-title">{t('Takvim bağlantısı')}</h2>
      <p className="muted center">{t('Takvimin yayın adresini (.ics) yapıştırın. Her 5 dakikada bir okunur. İçe aktarılan toplantılar yalnızca okunur.')}</p>
      {sum.rooms.length === 0 && <p className="muted center">{t('Önce Odalar sayfasından bir oda ekleyin.')}</p>}
      <div className="group">
        {sum.rooms.map((r) => (
          <div key={r.id} className="row stack">
            <strong>{r.name}</strong>
            {r.has_feed && (
              <small className="muted">
                {r.feed_host} · {t('Son eşitleme')}: {when(r.last_sync)}
                {r.last_count != null && ` · ${t('{n} toplantı', { n: r.last_count })}`}
              </small>
            )}
            {r.last_error && <small className="int-err">{t(r.last_error)}</small>}
            <div className="int-line">
              <input
                className="chip-input int-grow"
                type="url"
                placeholder={r.has_feed ? t('Adresi değiştirmek için yeni adresi yapıştırın') : 'https://…/calendar.ics'}
                value={urls[r.id] ?? ''}
                onChange={(e) => setUrls({ ...urls, [r.id]: e.target.value })}
              />
              <button className="btn small primary" disabled={busy === r.id || !(urls[r.id] ?? '').trim()} onClick={() => save(r)}>
                {t('Kaydet')}
              </button>
              {r.has_feed && (
                <>
                  <button className="btn small" disabled={busy === r.id} onClick={() => sync(r)}>
                    {t('Şimdi eşitle')}
                  </button>
                  <button className="btn small destructive" onClick={() => remove(r)}>
                    {t('Kaldır')}
                  </button>
                </>
              )}
            </div>
          </div>
        ))}
      </div>
      <div className="sheet-actions">
        <button className="btn" onClick={onClose}>
          {t('Kapat')}
        </button>
      </div>
    </Sheet>
  )
}

// ---------- incoming mail ----------

function MailSheet({ sum, toast, done, onClose }: P & { sum: Sum }) {
  const im = sum.imap
  const [f, setF] = useState({ enabled: im.enabled, host: im.host, port: String(im.port), security: im.security, user: im.user, password: '', folder: im.folder, accept_invalid: im.accept_invalid, after: im.after, move_to: im.move_to, domains: im.allowed_domains.join(', '), authserv_id: im.authserv_id ?? '' })
  const [emails, setEmails] = useState<Record<number, string>>(() => Object.fromEntries(sum.rooms.map((r) => [r.id, r.email ?? ''])))
  const [busy, setBusy] = useState(false)
  const [msg, setMsg] = useState('')
  const set = (k: string, v: string | boolean) => setF({ ...f, [k]: v })
  const save = async () => {
    setBusy(true)
    try {
      await api('/api/integrations/imap', {
        method: 'PUT',
        body: { enabled: f.enabled, host: f.host, port: Number(f.port) || 993, security: f.security, user: f.user, password: f.password || undefined, folder: f.folder, accept_invalid: f.accept_invalid, after: f.after, move_to: f.move_to, allowed_domains: f.domains.split(/[,\s]+/).filter(Boolean), authserv_id: f.authserv_id },
      })
      for (const r of sum.rooms) {
        const v = (emails[r.id] ?? '').trim()
        if (v !== (r.email ?? '')) await api(`/api/integrations/rooms/${r.id}`, { method: 'PUT', body: { email: v } })
      }
      setF((x) => ({ ...x, password: '' }))
      toast(t('Kaydedildi'))
      done()
    } catch (e) {
      toast(errMsg(e))
    }
    setBusy(false)
  }
  const check = async () => {
    setBusy(true)
    setMsg('')
    try {
      const r = await api('/api/integrations/imap/check', { body: {} })
      setMsg(r.ok ? t('Bağlantı tamam, {n} ileti işlendi.', { n: r.processed }) : t(r.error))
      done()
    } catch (e) {
      setMsg(errMsg(e))
    }
    setBusy(false)
  }
  return (
    <Sheet title={t('E-posta ile rezervasyon')} onClose={onClose}>
      <h2 className="sheet-title">{t('E-posta ile rezervasyon')}</h2>
      <p className="muted center">{t('Bir posta kutusu dakikada bir okunur. Takvim davetinde bir odanın adresi katılımcı olarak yer alıyorsa toplantı o odada oluşturulur ve düzenleyene kabul ya da ret yanıtı gider.')}</p>
      <div className="group">
        <label className="row">
          <span>{t('Açık')}</span>
          <input type="checkbox" className="switch" checked={f.enabled} onChange={(e) => set('enabled', e.target.checked)} />
        </label>
        <label className="row">
          <span>{t('Sunucu')}</span>
          <input className="inline-input" placeholder="imap.firma.com" value={f.host} onChange={(e) => set('host', e.target.value)} />
        </label>
        <label className="row">
          <span>{t('Bağlantı noktası')}</span>
          <input className="inline-input" inputMode="numeric" value={f.port} onChange={(e) => set('port', e.target.value.replace(/\D/g, ''))} />
        </label>
        <label className="row">
          <span>{t('Güvenlik')}</span>
          <select className="popup" value={f.security} onChange={(e) => set('security', e.target.value)}>
            <option value="tls">TLS</option>
            <option value="starttls">STARTTLS</option>
          </select>
        </label>
        <label className="row">
          <span>{t('Kullanıcı')}</span>
          <input className="inline-input" autoComplete="off" value={f.user} onChange={(e) => set('user', e.target.value)} />
        </label>
        <label className="row">
          <span>{t('Şifre')}</span>
          <input className="inline-input" type="password" autoComplete="new-password" placeholder={im.has_password ? t('Kayıtlı (değiştirmek için yazın)') : ''} value={f.password} onChange={(e) => set('password', e.target.value)} />
        </label>
        <label className="row">
          <span>{t('Klasör')}</span>
          <input className="inline-input" value={f.folder} onChange={(e) => set('folder', e.target.value)} />
        </label>
        <label className="row">
          <span>{t('İşlenen iletiler')}</span>
          <select className="popup" value={f.after} onChange={(e) => set('after', e.target.value)}>
            <option value="seen">{t('Okundu işaretle')}</option>
            <option value="move">{t('Klasöre taşı')}</option>
            <option value="delete">{t('Sil')}</option>
          </select>
        </label>
        {f.after === 'move' && (
          <label className="row">
            <span>{t('Taşınacak klasör')}</span>
            <input className="inline-input" value={f.move_to} onChange={(e) => set('move_to', e.target.value)} />
          </label>
        )}
        <label className="row stack">
          <span>{t('İzinli gönderen alan adları')}</span>
          <input className="chip-input int-grow" placeholder="firma.com, ortak.com" value={f.domains} onChange={(e) => set('domains', e.target.value)} />
          <small className="muted">{t('Boş bırakılırsa yalnızca davetler herkesten kabul edilir; “book” e-postaları için liste şarttır.')}</small>
        </label>
        <label className="row stack">
          <span>{t('Posta sunucusu kimliği (authserv-id)')}</span>
          <input className="chip-input int-grow" placeholder="mx.firma.com" value={f.authserv_id} onChange={(e) => set('authserv_id', e.target.value)} />
          <small className="muted">{t('Boşsa en üstteki Authentication-Results başlığına güvenilir. İptal ve güncelleme için DKIM/SPF doğrulaması şarttır.')}</small>
        </label>
        <label className="row">
          <span>{t('Sertifika hatalarını yok say')}</span>
          <input type="checkbox" className="switch" checked={f.accept_invalid} onChange={(e) => set('accept_invalid', e.target.checked)} />
        </label>
      </div>
      {f.accept_invalid && <p className="int-warn">{t('Uyarı: sunucunun kimliği doğrulanmaz, bağlantı araya girenlere açık olabilir. Yalnızca güvendiğiniz iç ağda kullanın.')}</p>}
      <h3 className="group-title">{t('Oda e-posta adresleri')}</h3>
      <div className="group">
        {sum.rooms.map((r) => (
          <label key={r.id} className="row">
            <span>{r.name}</span>
            <input className="inline-input" type="email" placeholder="oda@firma.com" value={emails[r.id] ?? ''} onChange={(e) => setEmails({ ...emails, [r.id]: e.target.value })} />
          </label>
        ))}
      </div>
      <p className="group-foot">{t('Gönderen adresi başlıktan okunur ve doğrulanmaz; bu yüzden izinli alan adı listesini kullanın.')}</p>
      {im.status.last_check && (
        <p className="muted center">
          {t('Son kontrol')}: {when(im.status.last_check)} {im.status.error ? `· ${t(im.status.error)}` : ''}
        </p>
      )}
      {msg && <p className="muted center">{msg}</p>}
      <div className="sheet-actions">
        <button className="btn" disabled={busy || !im.configured} onClick={check}>
          {t('Şimdi kontrol et')}
        </button>
        <button className="btn" onClick={onClose}>
          {t('Kapat')}
        </button>
        <button className="btn primary" disabled={busy} onClick={save}>
          {t('Kaydet')}
        </button>
      </div>
    </Sheet>
  )
}

// ---------- outgoing mail ----------

function SmtpSheet({ smtp, toast, done, onClose }: P & { smtp: Smtp }) {
  const [f, setF] = useState({ host: smtp.host, port: String(smtp.port), security: smtp.security, user: smtp.user, password: '', from: smtp.from, accept_invalid: smtp.accept_invalid })
  const [to, setTo] = useState('')
  const [busy, setBusy] = useState(false)
  const [msg, setMsg] = useState('')
  const set = (k: string, v: string | boolean) => setF({ ...f, [k]: v })
  const save = async () => {
    setBusy(true)
    try {
      await api('/api/integrations/smtp', { method: 'PUT', body: { host: f.host, port: Number(f.port) || 587, security: f.security, user: f.user, password: f.password || undefined, from: f.from, accept_invalid: f.accept_invalid } })
      setF((x) => ({ ...x, password: '' }))
      toast(t('Kaydedildi'))
      done()
    } catch (e) {
      toast(errMsg(e))
    }
    setBusy(false)
  }
  const test = async () => {
    setBusy(true)
    setMsg('')
    try {
      const r = await api('/api/integrations/smtp/test', { body: { to } })
      setMsg(r.ok ? t('Test e-postası gönderildi.') : t(r.error))
    } catch (e) {
      setMsg(errMsg(e))
    }
    setBusy(false)
  }
  return (
    <Sheet title={t('Giden e-posta')} onClose={onClose}>
      <h2 className="sheet-title">{t('Giden e-posta')}</h2>
      <p className="muted center">{t('Panelden ya da API ile rezervasyon yapıldığında, düzenleyenin adresi biliniyorsa ona onay e-postası gider. Davet yanıtları da bu sunucudan gönderilir.')}</p>
      <div className="group">
        <label className="row">
          <span>{t('Sunucu')}</span>
          <input className="inline-input" placeholder="smtp.firma.com" value={f.host} onChange={(e) => set('host', e.target.value)} />
        </label>
        <label className="row">
          <span>{t('Bağlantı noktası')}</span>
          <input className="inline-input" inputMode="numeric" value={f.port} onChange={(e) => set('port', e.target.value.replace(/\D/g, ''))} />
        </label>
        <label className="row">
          <span>{t('Güvenlik')}</span>
          <select className="popup" value={f.security} onChange={(e) => set('security', e.target.value)}>
            <option value="starttls">STARTTLS</option>
            <option value="tls">TLS</option>
            <option value="none">{t('Yok')}</option>
          </select>
        </label>
        <label className="row">
          <span>{t('Kullanıcı')}</span>
          <input className="inline-input" autoComplete="off" value={f.user} onChange={(e) => set('user', e.target.value)} />
        </label>
        <label className="row">
          <span>{t('Şifre')}</span>
          <input className="inline-input" type="password" autoComplete="new-password" placeholder={smtp.has_password ? t('Kayıtlı (değiştirmek için yazın)') : ''} value={f.password} onChange={(e) => set('password', e.target.value)} />
        </label>
        <label className="row">
          <span>{t('Gönderen adresi')}</span>
          <input className="inline-input" type="email" placeholder="roomcrow@firma.com" value={f.from} onChange={(e) => set('from', e.target.value)} />
        </label>
        <label className="row">
          <span>{t('Sertifika hatalarını yok say')}</span>
          <input type="checkbox" className="switch" checked={f.accept_invalid} onChange={(e) => set('accept_invalid', e.target.checked)} />
        </label>
      </div>
      {f.accept_invalid && <p className="int-warn">{t('Uyarı: sunucunun kimliği doğrulanmaz, bağlantı araya girenlere açık olabilir. Yalnızca güvendiğiniz iç ağda kullanın.')}</p>}
      <p className="group-foot">{t('Sunucu adını boş bırakıp kaydederseniz e-posta gönderimi kapanır.')}</p>
      <div className="group">
        <div className="row">
          <input className="inline-input left" type="email" placeholder={t('Test e-postasının gideceği adres')} value={to} onChange={(e) => setTo(e.target.value)} />
          <button className="btn small" disabled={busy || !to.includes('@') || !smtp.configured} onClick={test}>
            {t('Test e-postası')}
          </button>
        </div>
      </div>
      {!smtp.configured && <p className="group-foot">{t('Test için önce kaydedin.')}</p>}
      {msg && <p className="muted center">{msg}</p>}
      <div className="sheet-actions">
        <button className="btn" onClick={onClose}>
          {t('Kapat')}
        </button>
        <button className="btn primary" disabled={busy} onClick={save}>
          {t('Kaydet')}
        </button>
      </div>
    </Sheet>
  )
}

// ---------- webhooks ----------

type HookLog = { ts: number; event: string; ok: boolean; status: number | null; attempts: number; error: string | null }

function HooksSheet({ hooks, toast, done, onClose }: P & { hooks: Hook[] }) {
  const [edit, setEdit] = useState<Hook | 'new' | null>(null)
  const [logs, setLogs] = useState<{ id: number; rows: HookLog[] } | null>(null)
  const [msg, setMsg] = useState('')
  const test = async (h: Hook) => {
    setMsg('')
    try {
      const r = await api(`/api/integrations/hooks/${h.id}/test`, { body: {} })
      setMsg(r.ok ? t('Test gönderildi ({s}).', { s: r.status }) : t('Test başarısız: {e}', { e: r.error ?? '' }))
      done()
    } catch (e) {
      toast(errMsg(e))
    }
  }
  const showLog = (h: Hook) => api<HookLog[]>(`/api/integrations/hooks/${h.id}/log`).then((rows) => setLogs({ id: h.id, rows })).catch((e) => toast(errMsg(e)))
  const remove = (h: Hook) => api(`/api/integrations/hooks/${h.id}`, { method: 'DELETE' }).then(done).catch((e) => toast(errMsg(e)))
  if (edit) return <HookForm hook={edit === 'new' ? null : edit} toast={toast} done={() => (setEdit(null), done())} onClose={() => setEdit(null)} />
  return (
    <Sheet title={t('Web kancaları')} onClose={onClose}>
      <h2 className="sheet-title">{t('Web kancaları')}</h2>
      <p className="muted center">{t('Olay olduğunda adrese bir JSON mesajı gönderilir. Başarısız olursa 3 kez yeniden denenir.')}</p>
      {hooks.length > 0 && (
        <div className="group">
          {hooks.map((h) => (
            <div key={h.id} className="row stack">
              <strong>
                {h.name} <Chip ok={h.enabled && (h.last ? h.last.ok : true)}>{h.kind}</Chip>
              </strong>
              <small className="muted">
                {h.host} · {t('{n} olay', { n: h.events.length })}
                {h.last && ` · ${h.last.ok ? t('Son gönderim başarılı') : t('Son gönderim başarısız')} (${when(h.last.ts)})`}
              </small>
              <div className="int-line">
                <button className="btn small" onClick={() => setEdit(h)}>
                  {t('Düzenle')}
                </button>
                <button className="btn small" onClick={() => test(h)}>
                  {t('Test gönder')}
                </button>
                <button className="btn small" onClick={() => showLog(h)}>
                  {t('Kayıt')}
                </button>
                <button className="btn small destructive" onClick={() => remove(h)}>
                  {t('Sil')}
                </button>
              </div>
              {logs?.id === h.id && (
                <div className="int-log">
                  {logs.rows.length === 0 && <small className="muted">{t('Henüz gönderim yok.')}</small>}
                  {logs.rows.map((l, i) => (
                    <small key={i} className={l.ok ? 'muted' : 'int-err'}>
                      {when(l.ts)} · {l.event} · {l.ok ? 'OK' : l.error} {l.attempts > 1 ? `(×${l.attempts})` : ''}
                    </small>
                  ))}
                </div>
              )}
            </div>
          ))}
        </div>
      )}
      {msg && <p className="muted center">{msg}</p>}
      <div className="sheet-actions">
        <button className="btn" onClick={onClose}>
          {t('Kapat')}
        </button>
        <button className="btn primary" onClick={() => setEdit('new')}>
          {t('Uç nokta ekle')}
        </button>
      </div>
    </Sheet>
  )
}

function HookForm({ hook, toast, done, onClose }: P & { hook: Hook | null }) {
  const [f, setF] = useState({ name: hook?.name ?? '', url: '', kind: hook?.kind ?? 'generic', secret: '', enabled: hook?.enabled ?? true })
  const [events, setEvents] = useState<string[]>(hook?.events ?? ['booking.created', 'booking.cancelled'])
  const [clearSecret, setClearSecret] = useState(false)
  const [busy, setBusy] = useState(false)
  const save = async () => {
    setBusy(true)
    try {
      const body = { name: f.name, url: f.url || undefined, kind: f.kind, secret: clearSecret ? '' : f.secret || undefined, events, enabled: f.enabled }
      await (hook ? api(`/api/integrations/hooks/${hook.id}`, { method: 'PUT', body }) : api('/api/integrations/hooks', { body }))
      done()
    } catch (e) {
      toast(errMsg(e))
    }
    setBusy(false)
  }
  return (
    <Sheet title={t('Web kancası')} onClose={onClose}>
      <h2 className="sheet-title">{hook ? t('Uç noktayı düzenle') : t('Uç nokta ekle')}</h2>
      <div className="group">
        <label className="row">
          <span>{t('Ad')}</span>
          <input className="inline-input" value={f.name} onChange={(e) => setF({ ...f, name: e.target.value })} />
        </label>
        <label className="row">
          <span>{t('Tür')}</span>
          <select className="popup" value={f.kind} onChange={(e) => setF({ ...f, kind: e.target.value })}>
            <option value="generic">{t('Genel (JSON)')}</option>
            <option value="slack">Slack</option>
            <option value="teams">Microsoft Teams</option>
          </select>
        </label>
        <label className="row">
          <span>{t('Adres')}</span>
          <input className="inline-input" type="url" placeholder={hook ? t('Kayıtlı ({h}); değiştirmek için yazın', { h: hook.host }) : 'https://…'} value={f.url} onChange={(e) => setF({ ...f, url: e.target.value })} />
        </label>
        {f.kind === 'generic' && (
          <label className="row">
            <span>{t('İmza anahtarı')}</span>
            <input className="inline-input" type="password" autoComplete="new-password" placeholder={hook?.has_secret ? t('Kayıtlı (değiştirmek için yazın)') : t('İsteğe bağlı')} value={f.secret} onChange={(e) => setF({ ...f, secret: e.target.value })} />
          </label>
        )}
        {hook?.has_secret && f.kind === 'generic' && (
          <label className="row">
            <span>{t('Kayıtlı anahtarı sil')}</span>
            <input type="checkbox" className="switch" checked={clearSecret} onChange={(e) => setClearSecret(e.target.checked)} />
          </label>
        )}
        <label className="row">
          <span>{t('Açık')}</span>
          <input type="checkbox" className="switch" checked={f.enabled} onChange={(e) => setF({ ...f, enabled: e.target.checked })} />
        </label>
      </div>
      <h3 className="group-title">{t('Olaylar')}</h3>
      <div className="group">
        {EVENTS.map((ev) => (
          <label key={ev} className="row">
            <span>{t(EV_TR[ev])}</span>
            <input type="checkbox" className="switch" checked={events.includes(ev)} onChange={(e) => setEvents(e.target.checked ? [...events, ev] : events.filter((x) => x !== ev))} />
          </label>
        ))}
      </div>
      <p className="group-foot">{t('Genel türde her istek X-Roomcrow-Signature başlığıyla HMAC-SHA256 imzalanır.')}</p>
      <div className="sheet-actions">
        <button className="btn" onClick={onClose}>
          {t('Vazgeç')}
        </button>
        <button className="btn primary" disabled={busy || !f.name.trim() || (!hook && !f.url.trim())} onClick={save}>
          {t('Kaydet')}
        </button>
      </div>
    </Sheet>
  )
}

// ---------- API keys ----------

function KeysSheet({ keys, toast, done, onClose }: P & { keys: Key[] }) {
  const [name, setName] = useState('')
  const [write, setWrite] = useState(false)
  const [fresh, setFresh] = useState('')
  const create = async () => {
    try {
      const r = await api('/api/integrations/keys', { body: { name, write } })
      setFresh(r.key)
      setName('')
      done()
    } catch (e) {
      toast(errMsg(e))
    }
  }
  const revoke = (k: Key) => api(`/api/integrations/keys/${k.id}`, { method: 'DELETE' }).then(done).catch((e) => toast(errMsg(e)))
  return (
    <Sheet title={t('API anahtarları')} onClose={onClose}>
      <h2 className="sheet-title">{t('API anahtarları')}</h2>
      <p className="muted center">{t('Anahtar yalnızca bir kez gösterilir. Kullanım örnekleri için docs/API.md dosyasına bakın.')}</p>
      {fresh && (
        <div className="int-fresh">
          <small>{t('Yeni anahtar (şimdi kopyalayın, tekrar gösterilmez):')}</small>
          <code>{fresh}</code>
          <button className="btn small" onClick={() => navigator.clipboard?.writeText(fresh).then(() => toast(t('Kopyalandı')))}>
            {t('Kopyala')}
          </button>
        </div>
      )}
      {keys.length > 0 && (
        <div className="group">
          {keys.map((k) => (
            <div key={k.id} className="row stack">
              <strong>
                {k.name} <Chip ok={k.write ? 'warn' : true}>{k.write ? t('okuma + yazma') : t('salt okunur')}</Chip>
              </strong>
              <small className="muted">
                {k.prefix}… · {t('Son kullanım')}: {when(k.last_used)}
              </small>
              <button className="btn small destructive" onClick={() => revoke(k)}>
                {t('İptal et')}
              </button>
            </div>
          ))}
        </div>
      )}
      <h3 className="group-title">{t('Yeni anahtar')}</h3>
      <div className="group">
        <label className="row">
          <span>{t('Ad')}</span>
          <input className="inline-input" placeholder={t('örn. Lobi ekranı')} value={name} onChange={(e) => setName(e.target.value)} />
        </label>
        <label className="row">
          <span>{t('Rezervasyon yapabilsin')}</span>
          <input type="checkbox" className="switch" checked={write} onChange={(e) => setWrite(e.target.checked)} />
        </label>
      </div>
      <div className="sheet-actions">
        <button className="btn" onClick={onClose}>
          {t('Kapat')}
        </button>
        <button className="btn primary" disabled={!name.trim()} onClick={create}>
          {t('Anahtar oluştur')}
        </button>
      </div>
    </Sheet>
  )
}

// ---------- CSV ----------

type ImpRow = { line: number; room: string; title: string; start: string; end: string; status: string }
type Imp = { dry: boolean; ok: number; overlap: number; errors: number; rows: ImpRow[] }
const tz = () => -new Date().getTimezoneOffset()
const ymd = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`

function CsvSheet({ toast, done, onClose }: Omit<P, never>) {
  const [from, setFrom] = useState(ymd(new Date()))
  const [to, setTo] = useState(ymd(new Date(Date.now() + 30 * 86400000)))
  const [text, setText] = useState('')
  const [prev, setPrev] = useState<Imp | null>(null)
  const [busy, setBusy] = useState(false)
  const post = async (dry: boolean): Promise<Imp> => {
    const r = await fetch(`/api/integrations/csv/import?dry=${dry}&tz=${tz()}`, { method: 'POST', headers: { 'Content-Type': 'text/csv' }, body: text, credentials: 'same-origin' })
    const j = await r.json().catch(() => ({}))
    if (!r.ok) throw new Error(t(j.error ?? r.statusText))
    return j
  }
  const preview = async () => {
    setBusy(true)
    try {
      setPrev(await post(true))
    } catch (e) {
      toast(errMsg(e))
    }
    setBusy(false)
  }
  const run = async () => {
    setBusy(true)
    try {
      const r = await post(false)
      toast(t('{n} toplantı eklendi, {m} çakıştığı için atlandı', { n: r.ok, m: r.overlap }))
      setPrev(null)
      setText('')
      done()
    } catch (e) {
      toast(errMsg(e))
    }
    setBusy(false)
  }
  const file = (f?: File) => f?.text().then((s) => (setText(s), setPrev(null)))
  const label: Record<string, string> = { ok: t('Eklenecek'), overlap: t('Çakışıyor'), bad_room: t('Oda bulunamadı'), bad_time: t('Saat geçersiz'), bad_title: t('Başlık boş') }
  return (
    <Sheet title={t('CSV')} onClose={onClose}>
      <div className="event-sheet">
        <h2 className="sheet-title">{t('CSV')}</h2>
        <h3 className="group-title">{t('Dışa aktar')}</h3>
        <div className="group">
          <div className="row">
            <input type="date" className="chip-input" value={from} onChange={(e) => setFrom(e.target.value)} />
            <span className="muted">–</span>
            <input type="date" className="chip-input" value={to} onChange={(e) => setTo(e.target.value)} />
            <a className="btn small primary" href={`/api/integrations/csv/export?from=${from}&to=${to}&tz=${tz()}`}>
              {t('CSV indir')}
            </a>
          </div>
        </div>
        <h3 className="group-title">{t('İçe aktar')}</h3>
        <p className="group-foot int-foot">{t('Sütunlar: room, title, organizer, start, end. Tarih örneği: 2026-03-04 09:30. Oda adı Roomcrow’daki ile aynı olmalı.')}</p>
        <div className="group">
          <div className="row">
            <input type="file" accept=".csv,text/csv" onChange={(e) => file(e.target.files?.[0])} />
            <button className="btn small" disabled={busy || !text} onClick={preview}>
              {t('Önizle')}
            </button>
          </div>
        </div>
        {prev && (
          <>
            <p className="muted center">{t('{n} eklenecek, {m} çakışıyor, {k} hatalı', { n: prev.ok, m: prev.overlap, k: prev.errors })}</p>
            <div className="group int-scroll">
              {prev.rows.map((r) => (
                <div key={r.line} className="row">
                  <span>
                    {r.room} · {r.title}
                    <small className="muted"> {r.start} – {r.end}</small>
                  </span>
                  <Chip ok={r.status === 'ok' ? true : 'warn'}>{label[r.status] ?? r.status}</Chip>
                </div>
              ))}
            </div>
          </>
        )}
        <div className="sheet-actions">
          <button className="btn" onClick={onClose}>
            {t('Kapat')}
          </button>
          <button className="btn primary" disabled={busy || !prev || prev.ok === 0} onClick={run}>
            {t('İçe aktar')}
          </button>
        </div>
      </div>
    </Sheet>
  )
}
