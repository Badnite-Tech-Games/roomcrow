import { useCallback, useEffect, useRef, useState } from 'react'
import QRCode from 'qrcode'
import { api, ApiError, fmtTime, wsUrl, type DisplayState } from '../api'
import { setLang, t } from '../i18n'
import { RoomScreen } from './RoomScreen'

const TOKEN_KEY = 'rc_device_token'
const STATE_KEY = 'rc_last_state'
const AGENT_KEY = 'rc_agent'

// `roomcrow --screen` opens /display#agent=1&handoff=<one-time code>; the page swaps the code for the
// screen's token (see Display). The fragment is dropped at once.
const handoff = (() => {
  const h = new URLSearchParams(location.hash.slice(1))
  if (location.hash) history.replaceState(null, '', location.pathname)
  if (h.get('agent') !== '1') return null
  localStorage.setItem(AGENT_KEY, '1')
  const c = h.get('handoff')
  return c && /^[0-9a-f]{64}$/.test(c) ? c : null
})()
const byAgent = () => localStorage.getItem(AGENT_KEY) === '1'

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

/** OS / model / app for the status board: native bridge first, then the user agent. */
function deviceInfo() {
  let os = '', model = '', app = ''
  try {
    const i = JSON.parse(window.RoomcrowNative?.info?.() ?? '{}')
    os = String(i.os ?? '')
    model = String(i.model ?? '')
    app = String(i.app ?? '')
  } catch {}
  const ua = navigator.userAgent
  if (!os) {
    const m = /Android (\d+(?:\.\d+)?)/.exec(ua)
    const nt = /Windows NT (\d+)\.(\d+)/.exec(ua)
    const ios = /(?:iPhone|iPad).*? OS (\d+)/.exec(ua)
    const hint = (navigator as Navigator & { userAgentData?: { platform?: string } }).userAgentData?.platform
    os = m ? `Android ${m[1]}` : ios ? `iOS ${ios[1]}` : nt ? (+nt[1] >= 10 ? 'Windows 10/11' : 'Windows') : /Mac OS X/.test(ua) ? 'macOS' : /CrOS/.test(ua) ? 'ChromeOS' : /Linux/.test(ua) ? 'Linux' : hint ?? ''
  }
  if (!model) model = /Android[^;]*; ([^;)]+?)(?: Build|\))/.exec(ua)?.[1] ?? ''
  if (!app) app = window.RoomcrowNative ? 'Roomcrow Screen' : 'Browser'
  return { os: os.slice(0, 40), model: model.slice(0, 40), app: app.slice(0, 40) }
}

function health() {
  const mem = (performance as Performance & { memory?: { usedJSHeapSize: number } }).memory
  return {
    t: 'hb',
    ...deviceInfo(),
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
    RoomcrowNative?: { command(json: string): void; platform?(): string; info?(): string; kioskPin?(json: string): void }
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
  // Admin-password dialog for changes made on the screen (server says `lock`).
  const [ask, setAsk] = useState<{ path: string; body: Record<string, unknown> } | null>(null)
  const [askErr, setAskErr] = useState('')
  const locked = !!(state as { lock?: boolean } | null)?.lock
  const guard = (path: string, body: Record<string, unknown>) => {
    if (!locked) return act(path, body)
    setAskErr('')
    setAsk({ path, body })
  }

  const forget = useCallback(() => {
    localStorage.removeItem(TOKEN_KEY)
    localStorage.removeItem(STATE_KEY)
    setToken(null)
    setState(null)
  }, [])

  const secs = !!(state?.paired && state.look?.seconds)
  useEffect(() => {
    // The screen shows minutes only: re-render once a minute, checked every 5 s (old tablets); every second with a seconds clock.
    const t = setInterval(() => {
      const n = Date.now() + skew.current
      setNow((o) => (Math.floor(o / (secs ? 1000 : 60000)) === Math.floor(n / (secs ? 1000 : 60000)) ? o : n))
    }, secs ? 500 : 5000)
    return () => clearInterval(t)
  }, [secs])

  // Started by the agent: take its identity (a fresh one after re-pairing replaces the stored token).
  useEffect(() => {
    if (!handoff) return
    api<{ token: string }>('/api/display/handoff', { body: { code: handoff } })
      .then((r) => {
        if (localStorage.getItem(TOKEN_KEY) !== r.token) localStorage.removeItem(STATE_KEY)
        localStorage.setItem(TOKEN_KEY, r.token)
        setToken(r.token)
      })
      .catch(() => {})
  }, [])

  // First boot: get an identity from the server. Under the agent, the agent registers and reopens the page.
  useEffect(() => {
    if (token || byAgent()) return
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
      // The Android app checks the kiosk PIN offline against this salted hash.
      const kp = (s as { kiosk_pin?: unknown }).kiosk_pin
      if (kp) window.RoomcrowNative?.kioskPin?.(JSON.stringify(kp))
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
      case 'restart_app':
        // The Android app restarts itself; a plain browser reloads; an agent restarts the browser.
        if (window.RoomcrowNative) return window.RoomcrowNative.command(JSON.stringify(m))
        if (!byAgent()) location.reload()
        return
      default:
        // brightness, volume, mute, reboot, screenshot, exit_kiosk need the native shell (or the agent).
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
      setAsk(null)
    } catch (e) {
      // Wrong password: stay in the dialog, which shows the error itself.
      if (e instanceof ApiError && e.status === 403 && ask) {
        setAskErr(e.message)
        setPending(false)
        return
      }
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
          onBook={(minutes) => guard('/api/display/book', { minutes })}
          onEnd={(event_id) => guard('/api/display/end', { event_id })}
        />
      ) : (
        <Pairing code={state.pairing.code} expires={state.pairing.expires} now={now} />
      )}

      {!online && state?.paired && (
        <div className="offline-badge">{t('Bağlantı yok')}{lastSync ? ` · ${t('son güncelleme {t}', { t: fmtTime(lastSync / 1000) })}` : ''}</div>
      )}
      {ask && (
        <PasswordSheet
          err={askErr}
          pending={pending}
          onCancel={() => setAsk(null)}
          onOk={(password) => act(ask.path, { ...ask.body, password })}
        />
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
            {byAgent() && token && <KioskExit token={token} />}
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

/** Browser screens run by the agent: the kiosk PIN closes the browser (the agent keeps the screen managed). */
function KioskExit({ token }: { token: string }) {
  const [pin, setPin] = useState('')
  const [msg, setMsg] = useState('')
  const go = () =>
    api<{ agent: boolean }>('/api/display/kiosk_exit', { token, body: { pin } })
      .then((r) => setMsg(r.agent ? t('Tarayıcı kapanıyor…') : t('Ekran ajanı bağlı değil; tarayıcı kapatılamadı.')))
      .catch((e) => (setMsg(e instanceof Error ? e.message : t('İşlem başarısız')), setPin('')))
  return (
    <form className="secret-exit" onSubmit={(e) => (e.preventDefault(), pin && go())}>
      <input type="password" inputMode="numeric" autoComplete="off" maxLength={12} placeholder={t('Kiosk PIN')} value={pin} onChange={(e) => setPin(e.currentTarget.value.replace(/\D/g, ''))} />
      <button type="submit" disabled={!pin}>{t('Kiosktan çık')}</button>
      {msg && <span>{msg}</span>}
    </form>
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
            <li>{t("Yönetim panelinde “Ekran ekle”yi seçip kodu girin")}</li>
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

function PasswordSheet({ err, pending, onCancel, onOk }: { err: string; pending: boolean; onCancel: () => void; onOk: (pw: string) => void }) {
  const [pw, setPw] = useState('')
  const [shake, setShake] = useState(0)
  const timer = useRef<number | undefined>(undefined)
  const box = useRef<HTMLInputElement>(null)
  const idle = () => {
    clearTimeout(timer.current)
    timer.current = window.setTimeout(onCancel, 30000)
  }
  useEffect(() => {
    idle()
    box.current?.focus()
    return () => clearTimeout(timer.current)
  }, [])
  useEffect(() => {
    if (err) setShake((n) => n + 1)
  }, [err])
  return (
    <div className="pw-sheet" onPointerDown={idle} onKeyDown={idle}>
      <form
        className={`pw-card${shake ? (shake % 2 ? ' shake' : ' shake2') : ''}`}
        onSubmit={(e) => {
          e.preventDefault()
          if (pw) onOk(pw)
        }}
      >
        <h3>{t('Yönetici şifresi')}</h3>
        <p>{t('Bu ekranda değişiklik yapmak için yönetici şifresi gerekir.')}</p>
        <input ref={box} type="password" autoFocus autoComplete="off" value={pw} onChange={(e) => setPw(e.currentTarget.value)} placeholder={t('Şifre')} />
        <div className="pw-err">{err}</div>
        <div className="pw-actions">
          <button type="button" onClick={onCancel}>
            {t('Vazgeç')}
          </button>
          <button type="submit" className="primary" disabled={pending || !pw}>
            {t('Onayla')}
          </button>
        </div>
      </form>
    </div>
  )
}
