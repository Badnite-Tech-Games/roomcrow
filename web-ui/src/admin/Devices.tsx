import { useEffect, useRef, useState } from 'react'
import { AppWindow, Camera, Check, LogOut, Megaphone, Moon, Plus, Power, RotateCw, Sun, SunMedium, Trash2, Volume2, X } from 'lucide-react'
import { api, ApiError, fmtTime, type DeviceRow, type DisplayState, type Health, type Pending } from '../api'
import { RoomScreen } from '../display/RoomScreen'
import { t } from '../i18n'
import type { Data } from './Admin'

export function DevicesPage({ data, initialPairCode, initialSelected }: { data: Data; initialPairCode: string | null; initialSelected?: string | null }) {
  const [selected, setSelected] = useState<string | null>(initialSelected ?? null)
  const [pairing, setPairing] = useState<string | null>(initialPairCode)
  const [announce, setAnnounce] = useState(false)
  const device = data.devices.find((d) => d.id === selected)

  return (
    <>
      <main className="main">
        <header className="toolbar">
          <div>
            <h1>{t('Ekranlar')}</h1>
            <p className="muted">{data.devices.length ? t('{n} / {m} çevrimiçi', { n: data.devices.filter((d) => d.online).length, m: data.devices.length }) : ' '}</p>
          </div>
          <div className="toolbar-actions">
            {data.devices.length > 0 && (
              <button className="btn" onClick={() => setAnnounce(true)}>
                <Megaphone size={15} /> {t('Duyuru')}
              </button>
            )}
            <button className="btn primary" onClick={() => setPairing('')}>
              <Plus size={16} strokeWidth={2.5} /> {t('Ekran ekle')}
            </button>
          </div>
        </header>

        {data.pending.length > 0 && (
          <div className="waiting">
            {data.pending.map((p) => (
              <WaitingCard key={p.id} p={p} data={data} />
            ))}
          </div>
        )}

        {data.devices.length === 0 ? (
          <div className="empty">
            <div className="empty-art">
              <div />
            </div>
            <h2>{t('Henüz ekran yok')}</h2>
            <p className="muted">
              {t("Tablette Roomcrow Screen uygulamasını açın ya da tarayıcıda şu adresi açın:")} <span className="mono">{location.origin}/display</span>.{' '}
              {t('Ekran burada kendiliğinden belirir; tek tıkla odaya atayın.')}
            </p>
            <HowTo />
          </div>
        ) : (
          <div className="device-grid">
            {data.devices.map((d) => (
              <button key={d.id} className={`device-card${selected === d.id ? ' selected' : ''}`} onClick={() => setSelected(d.id)}>
                <Mirror id={d.id} tick={data.tick} dim={!d.online} />
                <div className="device-meta">
                  <div className="device-name">{d.name}</div>
                  <div className="device-sub">
                    <i className={`status-dot${d.online ? ' on' : ''}`} />
                    {d.online ? t('Çevrimiçi') : d.last_seen ? t('Son görülme {t}', { t: fmtTime(d.last_seen) }) : t('Çevrimdışı')}
                    {' · '}
                    {d.room_name ?? t('Oda yok')}
                  </div>
                </div>
              </button>
            ))}
          </div>
        )}
      </main>

      {device && <Inspector key={device.id} device={device} data={data} onClose={() => setSelected(null)} />}
      {pairing !== null && <PairSheet data={data} initial={pairing} onClose={() => setPairing(null)} />}
      {announce && <AnnounceSheet data={data} onClose={() => setAnnounce(false)} />}
    </>
  )
}

/** Live preview: renders the same component the door shows, from the same server state. */
const REPO = 'https://github.com/Badnite-Tech-Games/roomcrow/releases/latest'

/** The three ways to get a screen running, with the exact address to use. */
export function HowTo() {
  return (
    <div className="howto">
      <div>
        <b>{t('Android tablet')}</b>
        {t('Roomcrow Screen uygulamasını kurun; sunucuyu kendisi bulur.')}{' '}
        <a href={`${REPO}/download/roomcrow-screen.apk`} target="_blank" rel="noopener noreferrer">
          APK
        </a>
      </div>
      <div>
        <b>{t('Herhangi bir tarayıcı')}</b>
        <code>{location.origin}/display</code>
      </div>
      <div>
        <b>{t('Linux / Raspberry Pi')}</b>
        {t('Ayarlar sayfasındaki kiosk komutunu kullanın.')}
      </div>
    </div>
  )
}

/** A screen that is showing its pairing code right now: choose a room, one click. */
function WaitingCard({ p, data }: { p: Pending; data: Data }) {
  const [room, setRoom] = useState(() => String(data.rooms.find((r) => !data.devices.some((d) => d.room_id === r.id))?.id ?? ''))
  const [busy, setBusy] = useState(false)
  const add = async () => {
    setBusy(true)
    try {
      await api('/api/pair', { body: { code: p.code, room_id: room ? Number(room) : null } })
      data.toast(t('Ekran eşleştirildi'))
      data.reload()
    } catch (e) {
      data.toast(e instanceof Error ? e.message : t('Eşleştirilemedi'))
    } finally {
      setBusy(false)
    }
  }
  return (
    <div className="waiting-card">
      <div className="grow">
        <div className="code">{p.code.slice(0, 3)} {p.code.slice(3)}</div>
        <div className="muted">{t('Yeni ekran bekliyor')} · {p.platform}</div>
      </div>
      <select className="popup" value={room} onChange={(e) => setRoom(e.target.value)} aria-label={t('Oda')}>
        <option value="">{t('Sonra seç')}</option>
        {data.rooms.map((r) => (
          <option key={r.id} value={r.id}>
            {r.name}
          </option>
        ))}
      </select>
      <button className="btn primary" disabled={busy} onClick={add}>
        <Check size={15} strokeWidth={2.5} /> {t('Ekle')}
      </button>
    </div>
  )
}

function Mirror({ id, tick, dim }: { id: string; tick: number; dim?: boolean }) {
  const [s, setS] = useState<DisplayState | null>(null)
  const [now, setNow] = useState(Date.now())
  useEffect(() => {
    api<DisplayState>(`/api/devices/${id}/state`).then(setS).catch(() => {})
  }, [id, tick])
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 10000)
    return () => clearInterval(t)
  }, [])
  return (
    <div className={`bezel${dim ? ' dim' : ''}`}>
      <div className="mirror">{s?.paired && <RoomScreen state={s} now={now} />}</div>
    </div>
  )
}

function useCommand(data: Data) {
  /** Resolves true when the server accepted the command; "delivered" = handed to an open socket. */
  return async (targets: string[] | null, cmd: string, arg?: unknown) => {
    try {
      const r = await api('/api/command', { body: { targets, cmd, arg } })
      data.toast(r.delivered === r.targets ? t('İletildi') : t('{n}/{m} çevrimiçi ekrana iletildi', { n: r.delivered, m: r.targets }))
      return true
    } catch (e) {
      data.toast(e instanceof Error ? e.message : t('Gönderilemedi'))
      return false
    }
  }
}

function Inspector({ device, data, onClose }: { device: DeviceRow; data: Data; onClose: () => void }) {
  const [name, setName] = useState(device.name)
  const [msg, setMsg] = useState(device.override_msg ?? '')
  // Follow changes made elsewhere (another admin, the announcement sheet).
  useEffect(() => setName(device.name), [device.name])
  useEffect(() => setMsg(device.override_msg ?? ''), [device.override_msg])
  const [confirmRemove, setConfirmRemove] = useState(false)
  const send = useCommand(data)
  const one = [device.id]

  const save = (patch: Partial<{ name: string; room_id: number | null }>) =>
    api(`/api/devices/${device.id}`, { method: 'PATCH', body: patch })
      .then(data.reload)
      .catch((e) => data.toast(e.message))

  // Native commands need the Android app or a `roomcrow --screen` agent; a bare browser can only reload and sleep.
  const native = device.platform === 'android' || !!device.agent
  // An agent stays reachable after "exit kiosk" closed the browser (and its socket): it can bring it back.
  const reach = device.online || !!device.agent
  const actions: [string, React.ReactNode, string, boolean][] = [
    ['reload', <RotateCw size={18} />, t('Yenile'), true],
    ['sleep', <Moon size={18} />, t('Uyut'), true],
    ['wake', <Sun size={18} />, t('Uyandır'), true],
    ['clear_cache', <Trash2 size={18} />, t('Önbelleği temizle'), true],
    ['restart_app', <AppWindow size={18} />, t('Uygulamayı yeniden başlat'), native],
    ['reboot', <Power size={18} />, t('Cihazı yeniden başlat'), native],
    ['exit_kiosk', <LogOut size={18} />, t('Kiosktan çık'), native],
  ]
  const [shot, setShot] = useState<{ url: string; at: number } | null>(null)
  const [shooting, setShooting] = useState(false)
  useEffect(() => () => void (shot && URL.revokeObjectURL(shot.url)), [shot])
  /** Asks the screen for a screenshot, then polls for one newer than the request (up to 15 s). */
  const screenshot = async () => {
    setShooting(true)
    // Compare server timestamps only (the admin's clock may differ): wait for one newer than the last.
    const last = (r: Response | null) => Number(r?.ok ? r.headers.get('x-taken-at') ?? 0 : 0)
    const before = last(await fetch(`/api/devices/${device.id}/screenshot`).catch(() => null))
    if (await send(one, 'screenshot')) {
      for (let i = 0; i < 15; i++) {
        await new Promise((r) => setTimeout(r, 1000))
        const r = await fetch(`/api/devices/${device.id}/screenshot`).catch(() => null)
        const at = last(r)
        if (r?.ok && at > before) {
          setShot({ url: URL.createObjectURL(await r.blob()), at })
          break
        }
        if (i === 14) data.toast(t('Ekran görüntüsü gelmedi'))
      }
    }
    setShooting(false)
  }

  return (
    <aside className="inspector">
      <div className="inspector-head">
        <h2>{device.name}</h2>
        <button className="icon-btn" onClick={onClose} aria-label={t('Kapat')}>
          <X size={16} />
        </button>
      </div>

      <div className="group">
        <label className="row">
          <span>{t('Ad')}</span>
          <input
            className="inline-input"
            value={name}
            onChange={(e) => setName(e.target.value)}
            onBlur={() => name.trim() && name !== device.name && save({ name })}
            onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLInputElement).blur()}
          />
        </label>
        <label className="row">
          <span>{t('Oda')}</span>
          <select
            className="popup"
            value={device.room_id ?? ''}
            onChange={(e) => save({ room_id: e.target.value ? Number(e.target.value) : null })}
          >
            <option value="">{t('Atanmadı')}</option>
            {data.rooms.map((r) => (
              <option key={r.id} value={r.id}>
                {r.name}
              </option>
            ))}
          </select>
        </label>
        {(() => {
          let h: Health = {}
          try {
            h = device.health ? JSON.parse(device.health) : {}
          } catch {}
          const info: [string, string | undefined][] = [
            [t('Sistem'), h.os ?? device.platform],
            [t('Uygulama'), h.app ?? h.v],
            [t('Model'), h.model],
            [t('IP'), h.ip],
            [t('Çözünürlük'), h.w ? `${h.w}×${h.h}` : undefined],
            [t('Pil'), h.bat != null ? `${t('%{n}', { n: h.bat })}${h.chg ? ' ⚡' : ''}` : undefined],
          ]
          return info.filter(([, v]) => v).map(([k, v]) => (
            <div className="row" key={k}>
              <span>{k}</span>
              <span className="muted">{v}</span>
            </div>
          ))
        })()}
      </div>

      <div className="action-grid">
        {actions.map(([cmd, icon, label, ok]) => (
          <button key={cmd} className="action" disabled={!ok || !reach} title={ok ? undefined : t('Android uygulaması ya da roomcrow --screen gerekir')} onClick={() => send(one, cmd)}>
            {icon}
            <span>{label}</span>
          </button>
        ))}
        <button className="action" disabled={!reach || !native || shooting} onClick={screenshot}>
          <Camera size={18} />
          <span>{shooting ? t('Bekleniyor…') : t('Ekran görüntüsü')}</span>
        </button>
      </div>
      {shot && (
        <figure className="shot">
          <a href={shot.url} target="_blank" rel="noopener noreferrer">
            <img src={shot.url} alt={t('Ekran görüntüsü')} />
          </a>
          <figcaption className="muted">{fmtTime(shot.at)}</figcaption>
        </figure>
      )}

      <div className="group">
        <Slider icon={<Volume2 size={16} />} label={t('Ses')} disabled={!reach || !native} onCommit={(v) => send(one, 'volume', v)} />
        <Slider icon={<SunMedium size={16} />} label={t('Parlaklık')} disabled={!reach || !native} onCommit={(v) => send(one, 'brightness', v)} />
      </div>
      <p className="group-foot">
        {native
          ? device.agent
            ? t('Bu ekranı roomcrow --screen yönetiyor: ses, parlaklık, ekran görüntüsü, yeniden başlatma ve kiosktan çıkış çalışır.')
            : t('Android uygulaması: ses, parlaklık, ekran görüntüsü ve kiosktan çıkış çalışır; cihazı yeniden başlatma cihaz sahibi (device owner) modu ister.')
          : t('Bu ekran düz bir tarayıcı. Ses, parlaklık, ekran görüntüsü ve yeniden başlatma için Android uygulamasını ya da Linux/Windows’ta roomcrow --screen kullanın (Ayarlar > Ağ).')}
      </p>

      <h3 className="group-title">{t('Duyuru')}</h3>
      <div className="group pad">
        <textarea className="plain-area" rows={3} maxLength={280} placeholder={t('Bu ekranda tam ekran gösterilecek mesaj')} value={msg} onChange={(e) => setMsg(e.target.value)} />
        <div className="split">
          {device.override_msg && (
            <button className="btn" onClick={() => send(one, 'clear_override').then((ok) => ok && setMsg(''))}>
              {t('Kaldır')}
            </button>
          )}
          <button className="btn primary" disabled={!msg.trim()} onClick={() => send(one, 'override', msg)}>
            {t('Yayınla')}
          </button>
        </div>
      </div>

      <div className="group">
        {confirmRemove ? (
          <div className="row">
            <span className="muted">{t('Ekran yeniden kod gösterecek.')}</span>
            <span className="split">
              <button className="btn small" onClick={() => setConfirmRemove(false)}>
                {t('Vazgeç')}
              </button>
              <button
                className="btn small destructive"
                onClick={() =>
                  api(`/api/devices/${device.id}`, { method: 'DELETE' })
                    .then(() => (onClose(), data.reload()))
                    .catch((e) => data.toast(e.message))
                }
              >
                {t('Kaldır')}
              </button>
            </span>
          </div>
        ) : (
          <button className="row button danger" onClick={() => setConfirmRemove(true)}>
            {t('Eşleştirmeyi kaldır')}
          </button>
        )}
      </div>
    </aside>
  )
}

function Slider({ icon, label, disabled, onCommit }: { icon: React.ReactNode; label: string; disabled?: boolean; onCommit: (v: number) => void }) {
  const [v, setV] = useState(70)
  const sent = useRef(v)
  const commit = () => {
    if (v === sent.current) return
    sent.current = v
    onCommit(v)
  }
  return (
    <label className="row slider-row">
      {icon}
      <span>{label}</span>
      <input
        type="range"
        min={0}
        max={100}
        value={v}
        disabled={disabled}
        style={{ '--p': `${v}%` } as React.CSSProperties}
        onChange={(e) => setV(Number(e.target.value))}
        onPointerUp={commit}
        onKeyUp={commit}
      />
      <span className="slider-val">{v}</span>
    </label>
  )
}

export function Sheet({ title, onClose, children }: { title: string; onClose: () => void; children: React.ReactNode }) {
  useEffect(() => {
    const k = (e: KeyboardEvent) => e.key === 'Escape' && onClose()
    addEventListener('keydown', k)
    return () => removeEventListener('keydown', k)
  }, [onClose])
  return (
    <div className="sheet-veil" onMouseDown={onClose}>
      <div className="sheet" role="dialog" aria-label={title} onMouseDown={(e) => e.stopPropagation()}>
        {children}
      </div>
    </div>
  )
}

function PairSheet({ data, initial, onClose }: { data: Data; initial: string; onClose: () => void }) {
  const [digits, setDigits] = useState(() => Array.from({ length: 6 }, (_, i) => initial.replace(/\D/g, '')[i] ?? ''))
  const [name, setName] = useState('')
  const [room, setRoom] = useState('')
  const [err, setErr] = useState('')
  const [busy, setBusy] = useState(false)
  const refs = useRef<(HTMLInputElement | null)[]>([])
  const code = digits.join('')

  const put = (i: number, raw: string) => {
    const chars = raw.replace(/\D/g, '').split('')
    if (!chars.length) return setDigits((d) => d.map((x, j) => (j === i ? '' : x)))
    setDigits((d) => {
      const n = [...d]
      chars.slice(0, 6 - i).forEach((c, k) => (n[i + k] = c))
      return n
    })
    refs.current[Math.min(5, i + chars.length)]?.focus()
    setErr('')
  }

  const submit = async (e: React.FormEvent) => {
    e.preventDefault()
    setBusy(true)
    try {
      await api('/api/pair', { body: { code, name: name.trim() || undefined, room_id: room ? Number(room) : null } })
      data.toast(t('Ekran eşleştirildi'))
      data.reload()
      onClose()
    } catch (e) {
      setErr(e instanceof ApiError ? e.message : t('Eşleştirilemedi'))
    } finally {
      setBusy(false)
    }
  }

  return (
    <Sheet title={t('Ekran ekle')} onClose={onClose}>
      <form onSubmit={submit}>
        <h2 className="sheet-title">{t('Ekran ekle')}</h2>
        <p className="muted center">{t('Ekranda görünen 6 haneli kodu girin.')}</p>
        {data.pending.length === 0 && <HowTo />}
        <div className={`otp${err ? ' shake' : ''}`}>
          {digits.map((d, i) => (
            <input
              key={i}
              ref={(el) => {
                refs.current[i] = el
              }}
              value={d}
              inputMode="numeric"
              autoComplete="one-time-code"
              autoFocus={i === digits.findIndex((x) => !x) || (i === 0 && code.length === 6)}
              onChange={(e) => put(i, e.target.value)}
              onKeyDown={(e) => e.key === 'Backspace' && !d && i > 0 && refs.current[i - 1]?.focus()}
              onFocus={(e) => e.target.select()}
              className={i === 3 ? 'gap' : ''}
              aria-label={t('{n}. hane', { n: i + 1 })}
            />
          ))}
        </div>
        <div className="auth-err center">{err}</div>
        <div className="group">
          <label className="row">
            <span>{t('Ad')}</span>
            <input className="inline-input" placeholder={t('İsteğe bağlı')} value={name} onChange={(e) => setName(e.target.value)} />
          </label>
          <label className="row">
            <span>{t('Oda')}</span>
            <select className="popup" value={room} onChange={(e) => setRoom(e.target.value)}>
              <option value="">{t('Sonra seç')}</option>
              {data.rooms.map((r) => (
                <option key={r.id} value={r.id}>
                  {r.name}
                </option>
              ))}
            </select>
          </label>
        </div>
        <div className="sheet-actions">
          <button type="button" className="btn" onClick={onClose}>
            {t('Vazgeç')}
          </button>
          <button className="btn primary" disabled={code.length !== 6 || busy}>
            {t('Eşleştir')}
          </button>
        </div>
      </form>
    </Sheet>
  )
}

function AnnounceSheet({ data, onClose }: { data: Data; onClose: () => void }) {
  const [msg, setMsg] = useState('')
  const send = useCommand(data)
  const active = data.devices.filter((d) => d.override_msg).length
  return (
    <Sheet title={t('Duyuru')} onClose={onClose}>
      <h2 className="sheet-title">{t('Tüm ekranlara duyuru')}</h2>
      <p className="muted center">{t('Mesaj, kaldırılana kadar her ekranda tam ekran görünür.')}</p>
      <div className="group pad">
        <textarea className="plain-area" rows={4} maxLength={280} autoFocus placeholder={t("Örn. Yangın tatbikatı 14:00'te başlayacak.")} value={msg} onChange={(e) => setMsg(e.target.value)} />
      </div>
      <div className="sheet-actions">
        {active > 0 && (
          <button className="btn" onClick={() => send(null, 'clear_override').then((ok) => ok && onClose())}>
            {t('{n} duyuruyu kaldır', { n: active })}
          </button>
        )}
        <button className="btn primary destructive-fill" disabled={!msg.trim()} onClick={() => send(null, 'override', msg).then((ok) => ok && onClose())}>
          {t('Yayınla')}
        </button>
      </div>
    </Sheet>
  )
}
