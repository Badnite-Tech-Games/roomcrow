import { useCallback, useEffect, useRef, useState } from 'react'
import QRCode from 'qrcode'
import { api, ApiError, fmtTime, wsUrl, type DisplayState } from '../api'
import { setLang, t } from '../i18n'
import { RoomScreen } from './RoomScreen'

const TOKEN_KEY = 'rc_device_token'
const STATE_KEY = 'rc_last_state'

// Health report sent with every heartbeat; the panel's status board reads it.
const startedAt = Date.now()
let errorCount = 0
let lastError: string | null = null
const noteError = (msg: unknown) => {
  errorCount++
  lastError = String(msg).slice(0, 200)
}
addEventListener('error', (e) => noteError(e.message))
addEventListener('unhandledrejection', (e) => noteError(e.reason))
type Battery = { level: number; charging: boolean }
let battery: Battery | null = null
;(navigator as Navigator & { getBattery?: () => Promise<Battery> }).getBattery?.().then((b) => (battery = b)).catch(() => {})

function health() {
  const mem = (performance as Performance & { memory?: { usedJSHeapSize: number } }).memory
  return {
    t: 'hb',
    v: __APP_VERSION__,
    ua: navigator.userAgent.slice(0, 200),
    w: screen.width,
    h: screen.height,
    up: Math.round((Date.now() - startedAt) / 1000),
    mem: mem ? Math.round(mem.usedJSHeapSize / 1048576) : null,
    bat: battery ? Math.round(battery.level * 100) : null,
    chg: battery ? battery.charging : null,
    err: lastError,
    errs: errorCount,
  }
}

/** Native shells (Android WebView, Linux helper) may inject this bridge for hardware commands. */
declare global {
  interface Window {
    RoomcrowNative?: { command(json: string): void; platform?(): string }
  }
}

export default function Display() {
  const [token, setToken] = useState(() => localStorage.getItem(TOKEN_KEY))
  const [state, setState] = useState<DisplayState | null>(() => {
    // A power cut can leave a truncated cache; a kiosk must never die on it.
    try {
      return JSON.parse(localStorage.getItem(STATE_KEY) ?? 'null')
    } catch {
      localStorage.removeItem(STATE_KEY)
      return null
    }
  })
  // Kiosk clocks drift (no RTC, no NTP); follow the server's clock instead.
  const skew = useRef(0)
  const [now, setNow] = useState(Date.now())
  const [online, setOnline] = useState(false)
  const [lastSync, setLastSync] = useState<number | null>(null)
  const [sleeping, setSleeping] = useState(false)
  const [pending, setPending] = useState(false)
  const [toast, setToast] = useState<string | null>(null)
  const [secret, setSecret] = useState(false)

  const forget = useCallback(() => {
    localStorage.removeItem(TOKEN_KEY)
    localStorage.removeItem(STATE_KEY)
    setToken(null)
    setState(null)
  }, [])

  useEffect(() => {
    // The screen shows minutes only: re-render once a minute, checked every 5 s (old tablets).
    const t = setInterval(() => {
      const n = Date.now() + skew.current
      setNow((o) => (Math.floor(o / 60000) === Math.floor(n / 60000) ? o : n))
    }, 5000)
    return () => clearInterval(t)
  }, [])

  // First boot: get an identity from the server.
  useEffect(() => {
    if (token) return
    let retry: number
    const register = () =>
      api('/api/device/register', { body: { platform: window.RoomcrowNative?.platform?.() ?? 'web' } })
        .then((r) => {
          localStorage.setItem(TOKEN_KEY, r.token)
          setToken(r.token)
        })
        .catch(() => (retry = window.setTimeout(register, 5000)))
    register()
    return () => clearTimeout(retry)
  }, [token])

  const seq = useRef(0)
  const load = useCallback(async () => {
    if (!token) return
    const mine = ++seq.current
    try {
      const s = await api<DisplayState>('/api/display/state', { token })
      // Ignore answers that arrive after a newer request or after the token was dropped.
      if (mine !== seq.current || localStorage.getItem(TOKEN_KEY) !== token) return
      // +500 ms: the server sends whole seconds; never lag behind a meeting that just started.
      skew.current = s.now * 1000 + 500 - Date.now()
      setNow(Date.now() + skew.current)
      setState(s)
      setLastSync(Date.now())
      localStorage.setItem(STATE_KEY, JSON.stringify(s))
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) forget()
      // Network errors: keep showing the cached state.
    }
  }, [token, forget])

  const handleCmd = useCallback((m: { cmd: string; arg?: unknown }) => {
    switch (m.cmd) {
      case 'reload':
        return location.reload()
      case 'clear_cache':
        localStorage.removeItem(STATE_KEY)
        // `caches` is undefined on plain-HTTP origins.
        return void ('caches' in window ? caches.keys().then((ks) => Promise.all(ks.map((k) => caches.delete(k)))) : Promise.resolve())
          .catch(() => {})
          .finally(() => location.reload())
      case 'sleep':
        return setSleeping(true)
      case 'wake':
        return setSleeping(false)
      default:
        // brightness, volume, mute, reboot need the native shell.
        window.RoomcrowNative?.command(JSON.stringify(m))
    }
  }, [])

  useEffect(() => {
    if (!token) return
    let ws: WebSocket
    let closed = false
    let hb: number
    let retry: number
    const connect = () => {
      ws = new WebSocket(wsUrl('/ws/device'))
      ws.onopen = () => {
        ws.send(JSON.stringify({ t: 'auth', token }))
        setOnline(true)
        load()
        const beat = () => ws.readyState === 1 && ws.send(JSON.stringify(health()))
        beat()
        hb = window.setInterval(beat, 20000)
      }
      ws.onmessage = (e) => {
        let m
        try {
          m = JSON.parse(e.data)
        } catch {
          return
        }
        if (m.t === 'ping') ws.send(JSON.stringify({ t: 'pong', ts: m.ts }))
        else if (m.t === 'refresh' || m.t === 'paired') load()
        else if (m.t === 'unpaired' || m.t === 'auth_failed') forget()
        else if (m.t === 'cmd') handleCmd(m)
      }
      ws.onclose = () => {
        clearInterval(hb)
        setOnline(false)
        if (!closed) retry = window.setTimeout(connect, 3000)
      }
    }
    connect()
    const poll = window.setInterval(load, 60000)
    return () => {
      closed = true
      clearTimeout(retry)
      clearInterval(hb)
      clearInterval(poll)
      ws.close()
    }
  }, [token, load, forget, handleCmd])

  // Expired pairing code: ask for a fresh one, at most every 15 s if the server is away.
  const lastAsk = useRef(0)
  useEffect(() => {
    if (state && !state.paired && now / 1000 > state.pairing.expires && Date.now() - lastAsk.current > 15000) {
      lastAsk.current = Date.now()
      load()
    }
  }, [now, state, load])

  const toastTimer = useRef<number | undefined>(undefined)
  const act = async (path: string, body?: unknown) => {
    setPending(true)
    try {
      await api(path, { token: token!, body: body ?? {} })
      await load()
    } catch (e) {
      setToast(e instanceof Error ? e.message : t('İşlem başarısız'))
      clearTimeout(toastTimer.current)
      toastTimer.current = window.setTimeout(() => setToast(null), 3500)
    } finally {
      setPending(false)
    }
  }

  // The door speaks the language chosen in the panel, not the tablet's.
  const lang = state?.paired ? state.branding?.display_lang : state?.lang
  if (lang) setLang(lang)

  return (
    <div className="display-root">
      {!state ? (
        <div className="screen tone-idle boot">
          <div className="spinner" />
        </div>
      ) : state.paired ? (
        <RoomScreen
          state={state}
          now={now}
          pending={pending}
          onBook={(minutes) => act('/api/display/book', { minutes })}
          onEnd={(event_id) => act('/api/display/end', { event_id })}
        />
      ) : (
        <Pairing code={state.pairing.code} expires={state.pairing.expires} now={now} />
      )}

      {!online && state?.paired && (
        <div className="offline-badge">{t('Bağlantı yok')}{lastSync ? ` · ${t('son güncelleme {t}', { t: fmtTime(lastSync / 1000) })}` : ''}</div>
      )}
      {toast && <div className="display-toast">{toast}</div>}
      {sleeping && <div className="sleep-veil" onClick={() => setSleeping(false)} />}

      <SecretCorner onOpen={() => setSecret(true)} />
      {secret && (
        <div className="secret-sheet" onClick={() => setSecret(false)}>
          <div className="secret-card" onClick={(e) => e.stopPropagation()}>
            <h3>{t('Ekran bilgisi')}</h3>
            <dl>
              <dt>{t('Ad')}</dt>
              <dd>{state?.paired ? state.device.name : t('Eşleşmemiş')}</dd>
              <dt>{t('Sunucu')}</dt>
              <dd>{location.host}</dd>
              <dt>{t('Bağlantı')}</dt>
              <dd>{online ? t('Çevrimiçi') : t('Çevrimdışı')}</dd>
            </dl>
            <div className="secret-actions">
              <button onClick={() => location.reload()}>{t('Yenile')}</button>
              <button className="primary" onClick={() => setSecret(false)}>
                {t('Kapat')}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  )
}

/** 7 taps in the top-left corner within 5 s. The native shell adds the PIN-guarded kiosk exit on top. */
function SecretCorner({ onOpen }: { onOpen: () => void }) {
  const taps = useRef<number[]>([])
  return (
    <div
      className="secret-corner"
      onPointerDown={() => {
        const at = Date.now()
        taps.current = [...taps.current.filter((x) => at - x < 5000), at]
        if (taps.current.length >= 7) {
          taps.current = []
          onOpen()
        }
      }}
    />
  )
}

function Pairing({ code, expires, now }: { code: string; expires: number; now: number }) {
  const [qr, setQr] = useState('')
  const url = `${location.origin}/pair?code=${code}`
  useEffect(() => {
    QRCode.toDataURL(url, { margin: 0, width: 640, errorCorrectionLevel: 'M' }).then(setQr)
  }, [url])
  const left = Math.max(0, expires - now / 1000)

  return (
    <div className="screen tone-pair">
      <div className="pair-grid">
        <div>
          <div className="pair-eyebrow">{t('Yeni ekran')}</div>
          <h1 className="pair-title">{t('Bu ekranı eşleştirin')}</h1>
          <div className="pair-code" aria-label={code.split('').join(' ')}>
            <span>{code.slice(0, 3)}</span>
            <span>{code.slice(3)}</span>
          </div>
          <ol className="pair-steps">
            <li>{t("Yönetim panelinde Ekran Ekle'yi seçip kodu girin")}</li>
            <li>{t('ya da QR kodu telefon kamerasıyla okutun')}</li>
          </ol>
          <div className="pair-timer">
            <div style={{ width: `${(left / 600) * 100}%` }} />
          </div>
        </div>
        <div className="pair-qr">{qr && <img src={qr} alt={t('Eşleştirme QR kodu')} />}</div>
      </div>
    </div>
  )
}
