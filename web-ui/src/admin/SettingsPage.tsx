import { useEffect, useRef, useState, type ReactNode } from 'react'
import { Clock, Database, Globe, Info as InfoIcon, Lock, LogOut, Mail, Monitor, Network, Plus, Wifi, X } from 'lucide-react'
import { api, fmtDuration, type Look } from '../api'
import { AppearanceEditor } from './Appearance'
import { NoticePicker } from './NoticePicker'
import { CustomMarks } from './CustomMarks'
import { setCustom, type CustomDef, type WifiNet } from '../presets'
import { getLang, locale, setLang, t, type Lang } from '../i18n'
import '../settings.css'

type InfoLite = { version: string; tls: boolean; pin: string | null }
type Cfg = {
  tz: string
  date_fmt: 'dmy' | 'mdy' | 'ymd'
  time_fmt: '24' | '12'
  week_start: 'mon' | 'sun' | 'sat'
  work_start: string
  work_end: string
  quick_minutes: number
  default_notices: string[]
  custom_notices: CustomDef[]
  custom_ways: CustomDef[]
  kiosk_pin_default: boolean
  wifi_ssid: string
  wifi_password: string
  wifi_show: boolean
  wifi_extra: WifiNet[]
  audit_keep_days: number
  events_keep_days: number
  session_days: number
  listen_addr: string
  allow_nets: string[]
}
type Settings = {
  screen_lock?: boolean
  company: string | null
  city: string | null
  logo: number | null
  logo_mono: boolean
  display_lang: Lang
  weather: { temp: number } | null
  cfg: Cfg
}
type Net = {
  interfaces: { name: string; ip: string; v6: boolean }[]
  bind: string
  bind_ip: string
  port: number
  source: 'flag' | 'db' | 'default'
  fell_back: string | null
  configured: string
  tls: boolean
  allow: string[]
  allow_source: 'flag' | 'db' | 'default'
  allow_default: string[]
}
type Sys = { version: string; data_dir: string; uptime: number; db_bytes: number; os: string; arch: string; debug_build: boolean; counts: Record<string, number> }

const SECTIONS = [
  ['general', 'Genel', Globe],
  ['network', 'Ağ', Network],
  ['security', 'Güvenlik', Lock],
  ['wifi', 'Misafir Wi-Fi', Wifi],
  ['doors', 'Kapı ekranları', Monitor],
  ['notify', 'Bildirim / e-posta', Mail],
  ['data', 'Veri', Database],
  ['about', 'Hakkında', InfoIcon],
] as const
type Sec = (typeof SECTIONS)[number][0]

const TZ = ['Europe/Istanbul', 'Europe/London', 'Europe/Berlin', 'Europe/Paris', 'Europe/Moscow', 'Asia/Dubai', 'Asia/Baku', 'America/New_York', 'America/Chicago', 'America/Los_Angeles', 'Asia/Tokyo', 'UTC']

function Section({ title, foot, children }: { title: string; foot?: string; children: ReactNode }) {
  return (
    <>
      <h2 className="group-title">{title}</h2>
      <div className="group">{children}</div>
      {foot && <p className="group-foot">{foot}</p>}
    </>
  )
}

const fmtBytes = (n: number) => (n > 1 << 20 ? `${(n / (1 << 20)).toLocaleString(locale(), { maximumFractionDigits: 1 })} MB` : `${Math.max(1, Math.round(n / 1024))} KB`)

export function SettingsPage({ onLogout, toast, info, onBrand }: { onLogout: () => void; toast: (m: string) => void; info: InfoLite | null; onBrand: () => void }) {
  const [sec, setSec] = useState<Sec>('general')
  const [cfg, setCfg] = useState<Settings | null>(null)
  const [look, setLook] = useState<Look | null>(null)
  const [net, setNet] = useState<Net | null>(null)
  const [sys, setSys] = useState<Sys | null>(null)
  const [company, setCompany] = useState('')
  const [city, setCity] = useState('')
  const [d, setD] = useState<Cfg | null>(null) // text fields being edited
  const [allowText, setAllowText] = useState('')
  const [kpin, setKpin] = useState('')
  const fileRef = useRef<HTMLInputElement>(null)

  const apply = (c: Settings) => {
    if (cfg && (c.company !== cfg.company || c.logo !== cfg.logo)) onBrand()
    setCustom(c.cfg)
    setCfg(c)
    setCompany(c.company ?? '')
    setCity(c.city ?? '')
    setD(c.cfg)
    setAllowText(c.cfg.allow_nets.join('\n'))
  }
  const loadNet = () => api<Net>('/api/system/network').then(setNet).catch((e) => toast(e.message))
  useEffect(() => {
    api<Settings>('/api/settings').then(apply).catch((e) => toast(e.message))
    api<Look>('/api/look').then(setLook).catch((e) => toast(e.message))
    loadNet()
    api<Sys>('/api/system/info').then(setSys).catch(() => {})
  }, [])

  /** Saves only the given keys; confirms with a toast. */
  const save = (patch: Record<string, unknown>, quiet = false) =>
    api<Settings>('/api/settings', { method: 'PUT', body: patch })
      .then((c) => {
        apply(c)
        if (!quiet) toast(t('Kaydedildi'))
        if ('listen_addr' in patch || 'allow_nets' in patch) loadNet()
      })
      .catch((e) => {
        toast(e.message)
        if (cfg) apply(cfg)
      })

  const upload = async (f: File) => {
    const r = await fetch('/api/branding/logo', { method: 'PUT', headers: { 'Content-Type': f.type }, body: f })
    const j = await r.json().catch(() => ({}))
    if (!r.ok) return toast(t(j.error ?? 'Yüklenemedi'))
    setCfg((c) => c && { ...c, logo: j.logo })
    onBrand()
  }

  const c = cfg?.cfg
  const sel = (key: keyof Cfg, opts: [string | number, string][], label: string) => (
    <label className="row">
      <span>{label}</span>
      <select className="popup" value={String(c?.[key] ?? '')} disabled={!c} onChange={(e) => save({ [key]: typeof opts[0][0] === 'number' ? Number(e.target.value) : e.target.value })}>
        {opts.map(([v, l]) => (
          <option key={v} value={String(v)}>
            {l}
          </option>
        ))}
      </select>
    </label>
  )
  const txt = (key: 'wifi_ssid' | 'wifi_password', label: string, max: number, type = 'text') => (
    <label className="row">
      <span>{label}</span>
      <input
        className="inline-input"
        type={type}
        maxLength={max}
        value={d?.[key] ?? ''}
        disabled={!d}
        onChange={(e) => setD((x) => x && { ...x, [key]: e.target.value })}
        onBlur={() => d && d[key] !== c?.[key] && save({ [key]: d[key] })}
        onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLInputElement).blur()}
      />
    </label>
  )
  const num = (key: 'audit_keep_days' | 'events_keep_days' | 'session_days', label: string, hint: string) => (
    <label className="row">
      <span>{label}</span>
      <input
        className="inline-input num"
        inputMode="numeric"
        value={d?.[key] ?? ''}
        disabled={!d}
        onChange={(e) => setD((x) => x && { ...x, [key]: Number(e.target.value.replace(/\D/g, '')) })}
        onBlur={() => d && d[key] !== c?.[key] && save({ [key]: d[key] })}
      />
      <span className="muted hint">{hint}</span>
    </label>
  )
  const timeRow = (key: 'work_start' | 'work_end', label: string) => (
    <label className="row">
      <span>{label}</span>
      <input type="time" className="chip-input" value={d?.[key] ?? ''} disabled={!d} onChange={(e) => setD((x) => x && { ...x, [key]: e.target.value })} onBlur={() => d && d[key] && d[key] !== c?.[key] && save({ [key]: d[key] })} />
    </label>
  )

  // The address that the server uses after the next restart.
  const wantBind = c ? c.listen_addr || (net?.tls ? '0.0.0.0' : '127.0.0.1') : ''
  const allowDiffers = !!net && !!c && net.allow_source !== 'flag' && (c.allow_nets.length ? JSON.stringify(c.allow_nets) !== JSON.stringify(net.allow) : net.allow_source === 'db')
  const pendingRestart = !!net && !!c && ((net.source !== 'flag' && wantBind !== net.bind_ip) || allowDiffers)
  const bindChoice = c?.listen_addr ?? ''
  const isCustom = !!bindChoice && !['0.0.0.0', '::', '127.0.0.1', '::1'].includes(bindChoice) && !net?.interfaces.some((i) => i.ip === bindChoice)

  const body: Record<Sec, ReactNode> = {
    general: (
      <>
        <Section title={t('Dil')} foot={t('Panel dili bu tarayıcıda saklanır. Kapı ekranları dili hemen alır.')}>
          <label className="row">
            <span>{t('Panel')}</span>
            <select className="popup" value={getLang()} onChange={(e) => (setLang(e.target.value as Lang, true), location.reload())}>
              <option value="tr">Türkçe</option>
              <option value="en">English</option>
            </select>
          </label>
          <label className="row">
            <span>{t('Kapı ekranları')}</span>
            <select className="popup" value={cfg?.display_lang ?? 'tr'} disabled={!cfg} onChange={(e) => save({ display_lang: e.target.value })}>
              <option value="tr">Türkçe</option>
              <option value="en">English</option>
            </select>
          </label>
        </Section>

        <Section title={t('Şirket')} foot={t('Şirket adı ve logo, ekranların üst şeridinde ve yönetim panelinde Roomcrow yerine görünür. Beyaz gösterim yalnız ekranlarda uygulanır, renkli zeminde en iyi sonucu verir.')}>
          <label className="row">
            <span>{t('Şirket adı')}</span>
            <input
              className="inline-input"
              placeholder={t('İsteğe bağlı')}
              value={company}
              onChange={(e) => setCompany(e.target.value)}
              onBlur={() => company.trim() !== (cfg?.company ?? '') && save({ company })}
              onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLInputElement).blur()}
            />
          </label>
          <div className="row">
            <span>Logo</span>
            {cfg?.logo && (
              <span className="logo-preview">
                <img className={cfg.logo_mono ? 'mono' : ''} src={`/api/branding/logo?v=${cfg.logo}`} alt="" />
              </span>
            )}
            <input ref={fileRef} type="file" hidden accept="image/png,image/jpeg,image/webp,image/svg+xml" onChange={(e) => { const f = e.target.files?.[0]; if (f) upload(f).catch(() => toast(t('Yüklenemedi'))); e.target.value = '' }} />
            {cfg?.logo && (
              <button className="btn small" onClick={() => api('/api/branding/logo', { method: 'DELETE' }).then(() => (setCfg((x) => x && { ...x, logo: null }), onBrand())).catch((e) => toast(e.message))}>
                {t('Kaldır')}
              </button>
            )}
            <button className="btn small" onClick={() => fileRef.current?.click()}>
              {cfg?.logo ? t('Değiştir') : t('Yükle')}
            </button>
          </div>
          <label className="row">
            <span>{t('Logoyu beyaz göster')}</span>
            <input type="checkbox" className="switch" checked={cfg?.logo_mono ?? true} onChange={(e) => save({ logo_mono: e.target.checked })} />
          </label>
        </Section>

        <Section title={t('Tarih ve saat')} foot={t('Saat dilimi boşsa sunucunun ve tarayıcının saati kullanılır.')}>
          <label className="row">
            <span>{t('Saat dilimi')}</span>
            <select className="popup" value={c?.tz ?? ''} disabled={!c} onChange={(e) => save({ tz: e.target.value })}>
              <option value="">{t('Otomatik')}</option>
              {[...new Set([...(c?.tz ? [c.tz] : []), ...TZ])].map((z) => (
                <option key={z}>{z}</option>
              ))}
            </select>
          </label>
          {sel('date_fmt', [['dmy', '31.12.2026'], ['mdy', '12/31/2026'], ['ymd', '2026-12-31']], t('Tarih biçimi'))}
          {sel('time_fmt', [['24', '14:30'], ['12', '2:30 PM']], t('Saat biçimi'))}
          {sel('week_start', [['mon', t('Pazartesi')], ['sun', t('Pazar')], ['sat', t('Cumartesi')]], t('Hafta başlangıcı'))}
        </Section>

        <Section title={t('Hava durumu')} foot={t("Veri Open-Meteo'dan 15 dakikada bir alınır. Sunucunun internete çıkışı yoksa ekranda gösterilmez.")}>
          <label className="row">
            <span>{t('Şehir')}</span>
            <input
              className="inline-input"
              placeholder={t('Kapalı')}
              value={city}
              onChange={(e) => setCity(e.target.value)}
              onBlur={() => city.trim() !== (cfg?.city ?? '') && save({ city })}
              onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLInputElement).blur()}
            />
          </label>
          {cfg?.city && (
            <div className="row">
              <span>{t('Şu an')}</span>
              <span className="muted">{cfg.weather ? `${cfg.weather.temp}°` : t('Veri bekleniyor…')}</span>
            </div>
          )}
        </Section>
      </>
    ),

    network: (
      <>
        <Section title={t('Dinleme adresi')} foot={t('Sunucunun hangi ağ arayüzünden bağlantı kabul edeceğini seçer. Kayıt kalıcıdır ama sunucu yeniden başlatılınca uygulanır.')}>
          <div className="row">
            <span>{t('Şu an dinlenen')}</span>
            <code className="mono">{net?.bind ?? '—'}</code>
            <span className="chip">{net ? ({ flag: t('komut satırı'), db: t('ayar'), default: t('varsayılan') } as const)[net.source] : ''}</span>
          </div>
          {net?.fell_back && <div className="row warn-row">{t('Kayıtlı adres açılamadı, varsayılana dönüldü:')} {net.fell_back}</div>}
          <label className="row">
            <span>{t('Adres')}</span>
            <select
              className="popup"
              disabled={!c || !net || net.source === 'flag'}
              value={isCustom ? '__custom' : bindChoice}
              onChange={(e) => (e.target.value === '__custom' ? setD((x) => x && { ...x, listen_addr: ' ' }) : save({ listen_addr: e.target.value }))}
            >
              <option value="">{t('Varsayılan')} ({net?.tls ? '0.0.0.0' : '127.0.0.1'})</option>
              <option value="0.0.0.0">{t('Tüm arayüzler (0.0.0.0)')}</option>
              <option value="127.0.0.1">{t('Yalnız bu bilgisayar (127.0.0.1)')}</option>
              {net?.interfaces.map((i) => (
                <option key={i.ip} value={i.ip}>
                  {i.ip} · {i.name}
                  {i.v6 ? ' (IPv6)' : ''}
                </option>
              ))}
              <option value="__custom">{t('Özel…')}</option>
            </select>
          </label>
          {(isCustom || d?.listen_addr === ' ') && (
            <label className="row">
              <span>{t('Özel adres')}</span>
              <input className="inline-input mono" placeholder="192.168.1.20" value={d?.listen_addr.trim() ?? ''} onChange={(e) => setD((x) => x && { ...x, listen_addr: e.target.value })} onBlur={() => d && d.listen_addr.trim() !== (c?.listen_addr ?? '') && save({ listen_addr: d.listen_addr.trim() })} />
            </label>
          )}
          <div className="row">
            <span>{t('Bağlantı noktası')}</span>
            <code className="mono">{net?.port ?? '—'}</code>
            <span className="muted hint">--port</span>
          </div>
          <div className="row">
            <span>HTTPS</span>
            <span className={net?.tls ? 'ok-text' : 'danger-text'}>{net ? (net.tls ? t('Açık') : t('KAPALI (yalnız ters vekil, 127.0.0.1)')) : '—'}</span>
          </div>
          {net?.source === 'flag' && <div className="row muted">{t('Adres komut satırından (--bind) verilmiş; o geçerli olur, buradaki ayar yok sayılır.')}</div>}
          {pendingRestart && c && (
            <div className="row warn-row">
              {t('Yeniden başlatma gerekli: sunucu yeniden başlayınca')} <b>{c.listen_addr || t('varsayılan adres')}</b> {t('üzerinde dinler. Adres açılamazsa varsayılana döner ve günlüğe yazılır.')}
            </div>
          )}
        </Section>

        <Section title={t('İzinli istemci ağları')} foot={t('Her satır bir CIDR (örnek 192.168.1.0/24). Boş bırakırsanız yalnız özel ve yerel ağlar bağlanabilir. Kendi adresinizi dışarıda bırakan liste kaydedilmez.')}>
          <div className="row stack">
            <span className="muted">
              {t('Geçerli')}: {net?.allow.join(', ') ?? '—'} ({net ? ({ flag: t('komut satırı'), db: t('ayar'), default: t('varsayılan') } as const)[net.allow_source] : ''})
            </span>
            <textarea className="field area" rows={4} disabled={net?.allow_source === 'flag'} placeholder={(net?.allow_default ?? []).join('\n')} value={allowText} onChange={(e) => setAllowText(e.target.value)} />
            <button className="btn small primary" disabled={net?.allow_source === 'flag'} onClick={() => save({ allow_nets: allowText.split(/[\n,;]+/).map((s) => s.trim()).filter(Boolean) })}>
              {t('Kaydet')}
            </button>
          </div>
        </Section>

        <Section title={t('Bağlantı güvenliği')} foot={t("Ekranlar bu parmak izini mDNS üzerinden alıp sabitler; Linux kiosk Chromium'u --ignore-certificate-errors-spki-list ile açar. Tarayıcıların uyarı göstermemesi için kurum sertifikanızı --tls-cert ve --tls-key ile verebilirsiniz.")}>
          <div className="row">
            <span>
              <Lock size={15} /> {t('Şifreleme')}
            </span>
            <span className={info?.tls ? 'ok-text' : 'danger-text'}>{info ? (info.tls ? (info.pin ? t('TLS · kendinden imzalı sertifika') : t('TLS · kurum sertifikası')) : t('KAPALI')) : '—'}</span>
          </div>
          {info?.pin && (
            <div className="row stack">
              <span>{t('Sertifika parmak izi (SPKI)')}</span>
              <code className="pin" onClick={() => navigator.clipboard?.writeText(info.pin!).then(() => toast(t('Kopyalandı')))}>
                {info.pin}
              </code>
            </div>
          )}
          <div className="row">
            <span>{t('Ekran adresi')}</span>
            <span className="muted mono">{location.origin}/display</span>
          </div>
        </Section>

        {info?.pin && (
          <Section title={t('Linux ve Windows ekranları')} foot={t('Ekran olacak bilgisayarda Roomcrow programıyla bu komutu çalıştırın: tarayıcıyı kiosk modunda açar, kapanırsa yeniden açar ve panelden ses, parlaklık, ekran görüntüsü, yeniden başlatma ve kiosktan çıkış komutlarını uygular. --autostart her oturum açılışında başlatır.')}>
            {[
              ['Windows', `roomcrow-windows-x64.exe --screen ${location.host} --pin ${info.pin} --autostart`],
              ['Linux', `./roomcrow --screen ${location.host} --pin ${info.pin} --autostart`],
            ].map(([os, cmd]) => (
              <div className="row stack" key={os}>
                <span>{os}</span>
                <code className="pin" onClick={() => navigator.clipboard?.writeText(cmd).then(() => toast(t('Kopyalandı')))}>
                  {cmd}
                </code>
              </div>
            ))}
          </Section>
        )}
      </>
    ),

    security: (
      <>
        <Section title={t('Kapı ekranı kilidi')} foot={t('Açıkken, kapı ekranında rezervasyon yapmak ve toplantıyı erken bitirmek için sahip ya da yönetici şifresi gerekir.')}>
          <label className="row">
            <span>{t('Kapı ekranındaki işlemler için yönetici şifresi iste')}</span>
            <input type="checkbox" className="switch" checked={cfg?.screen_lock ?? true} onChange={(e) => save({ screen_lock: e.target.checked })} />
          </label>
        </Section>
        <Section title={t('Kiosk PIN')} foot={t('Ekranlarda kiosktan çıkmak ve Android ayarlarını açmak için gerekir (sol üst köşeye 5 saniyede 7 dokunuş). Varsayılan PIN 1234; kurulumdan sonra değiştirin. Yeni PIN ekranlara birkaç saniyede ulaşır.')}>
          <div className="row">
            <span>{t('Durum')}</span>
            <span className={c?.kiosk_pin_default ? 'danger-text' : 'ok-text'}>{c ? (c.kiosk_pin_default ? t('Varsayılan PIN (1234) kullanılıyor') : t('Özel PIN ayarlı')) : '—'}</span>
          </div>
          <form className="row" onSubmit={(e) => (e.preventDefault(), /^\d{4,12}$/.test(kpin) ? save({ kiosk_pin: kpin }).then(() => setKpin('')) : toast(t('PIN 4-12 rakam olmalı')))}>
            <span>{t('Yeni PIN')}</span>
            <input className="inline-input num" type="password" inputMode="numeric" autoComplete="new-password" maxLength={12} placeholder="4-12" value={kpin} onChange={(e) => setKpin(e.target.value.replace(/\D/g, ''))} />
            <button className="btn small primary" disabled={!kpin}>{t('Kaydet')}</button>
            {c && !c.kiosk_pin_default && (
              <button type="button" className="btn small" onClick={() => save({ kiosk_pin: '' })}>
                {t('Varsayılana dön')}
              </button>
            )}
          </form>
        </Section>
        <Section title={t('Oturum')} foot={t('Süre dolunca yeniden giriş gerekir. Değişiklik yeni girişlerde geçerlidir.')}>
          {num('session_days', t('Oturum süresi'), t('gün (1–90)'))}
        </Section>
        <Section title={t('Şifre ve giriş')} foot={t('Şifreler Argon2 ile saklanır. Kullanıcıları Kullanıcılar sayfasından yönetin.')}>
          <div className="row">
            <span>{t('Şifre kuralı')}</span>
            <span className="muted">{t('en az 8 karakter')}</span>
          </div>
          <div className="row">
            <span>{t('Başarısız giriş sınırı')}</span>
            <span className="muted">{t('5 dakikada 10 deneme, sonra bekleme (IP başına)')}</span>
          </div>
        </Section>
      </>
    ),

    wifi: (
      <>
        <Section title={t('Misafir Wi-Fi')} foot={t('Açıksa, “Wi-Fi bilgisi” duyurusu seçilen toplantılarda kapı ekranı ağ adını ve şifreyi gösterir.')}>
          {txt('wifi_ssid', t('Ağ adı (SSID)'), 32)}
          {txt('wifi_password', t('Şifre'), 63)}
          <label className="row">
            <span>{t('Kapı ekranlarında göster')}</span>
            <input type="checkbox" className="switch" checked={c?.wifi_show ?? false} onChange={(e) => save({ wifi_show: e.target.checked })} />
          </label>
        </Section>
        <Section title={t('Diğer misafir ağları')} foot={t('Toplantı düzenlerken “Wi-Fi bilgisi” duyurusunu seçince bu ağlardan biri seçilebilir; kapıda o toplantı için o ağ görünür. En fazla 10.')}>
          {c && <WifiList value={c.wifi_extra ?? []} onChange={(v) => save({ wifi_extra: v }, true)} />}
        </Section>
      </>
    ),

    doors: (
      <>
        <Section title={t('Çalışma saatleri')} foot={t('Kapı ekranı zaman çizgisi ve panodaki doluluk bu aralığı kullanır.')}>
          {timeRow('work_start', t('Başlangıç'))}
          {timeRow('work_end', t('Bitiş'))}
        </Section>
        <Section title={t('Hızlı rezervasyon')}>{sel('quick_minutes', [15, 30, 45, 60, 90, 120].map((m) => [m, t('{m} dk', { m })] as [number, string]), t('Varsayılan süre'))}</Section>
        <Section title={t('Varsayılan duyurular')} foot={t('Tüm odalardaki toplantılarda kapıda gösterilir. Odaya özel duyuruları Odalar sayfasından verin.')}>
          {c && <NoticePicker value={c.default_notices} onChange={(v) => save({ default_notices: v })} />}
        </Section>
        <Section title={t('Özel duyurular')} foot={t('Hazır listede olmayan duyuruları (ör. “Bisiklet park etmeyin”) kendiniz ekleyin; ikon kütüphanesinden ikon seçin. Duyuru seçicilerde hazır olanların yanında görünür.')}>
          {c && <CustomMarks tones value={c.custom_notices} onChange={(v) => save({ custom_notices: v }, true)} />}
        </Section>
        <Section title={t('Özel yön işaretleri')} foot={t('Hazır yön türlerine (Giriş, Tuvalet, Asansör…) ek yerler, ör. “Laboratuvar”, “Toplantı salonu B”. Odalar sayfasında yön işareti eklerken seçilir.')}>
          {c && <CustomMarks value={c.custom_ways} onChange={(v) => save({ custom_ways: v }, true)} />}
        </Section>
        <h2 className="group-title">{t('Kapı ekranı görünümü')}</h2>
        {look && cfg && (
          <AppearanceEditor value={look} toast={toast} branding={{ company: cfg.company, logo: cfg.logo, logo_mono: cfg.logo_mono, weather: null }} onSave={(l) => api<Look>('/api/look', { method: 'PUT', body: l }).catch((e) => toast(e.message))} />
        )}
        <p className="group-foot">{t('Tüm odalar için geçerlidir. Bir odaya kendi görünümünü Odalar sayfasından verebilirsiniz.')}</p>
      </>
    ),

    notify: (
      <Section title={t('Bildirim / e-posta')} foot={t('E-posta, webhook ve takvim bağlantıları Entegrasyonlar sayfasındadır.')}>
        <div className="row">
          <span>
            <Mail size={15} /> {t('SMTP, webhook, ICS')}
          </span>
          <span className="muted">{t('Entegrasyonlar sayfasından ayarlayın')}</span>
        </div>
      </Section>
    ),

    data: (
      <>
        <Section title={t('Yedek')} foot={t('SQLite veritabanının anlık kopyasını indirir (kullanıcılar ve şifre özetleri dahil). Güvenli bir yerde saklayın.')}>
          <div className="row">
            <span>{t('Veritabanı yedeği')}</span>
            <a className="btn small primary" href="/api/backup" download>
              {t('İndir')}
            </a>
          </div>
        </Section>
        <Section title={t('Saklama süresi')} foot={t('Eski kayıtlar 6 saatte bir silinir. Toplantıları silme kapalıyken (0) hiçbiri silinmez.')}>
          {num('audit_keep_days', t('Kayıtlar'), t('gün (7–3650)'))}
          {num('events_keep_days', t('Eski toplantıları sil'), t('gün sonra (0 = kapalı, ya da 30–3650)'))}
        </Section>
      </>
    ),

    about: (
      <>
        <Section title={t('Sunucu')} foot={t('Ekranlar sunucuyu yerel ağda _roomcrow._tcp ile kendiliğinden bulur.')}>
          <div className="row"><span>{t('Sürüm')}</span><span className="muted">{info?.version ?? '—'}{sys?.debug_build ? ' (debug)' : ''}</span></div>
          <div className="row"><span>{t('Adres')}</span><span className="muted mono">{location.host}</span></div>
          <div className="row"><span>{t('Veri klasörü')}</span><span className="muted mono wrap">{sys?.data_dir ?? '—'}</span></div>
          <div className="row"><span>{t('Çalışma süresi')}</span><span className="muted">{sys ? fmtDuration(sys.uptime) : '—'}</span></div>
          <div className="row"><span>{t('Veritabanı boyutu')}</span><span className="muted">{sys ? fmtBytes(sys.db_bytes) : '—'}</span></div>
          <div className="row"><span>{t('Derleme')}</span><span className="muted">{sys ? `${sys.os} / ${sys.arch}` : '—'}</span></div>
          {sys && <div className="row"><span>{t('Kayıt sayıları')}</span><span className="muted">{t('{r} oda · {e} toplantı · {d} ekran · {u} kullanıcı', { r: sys.counts.rooms, e: sys.counts.events, d: sys.counts.devices, u: sys.counts.users })}</span></div>}
        </Section>
        <div className="group about">
          <div className="row stack">
            <span>
              <img src="/icon.svg" alt="" /> <b>Roomcrow</b> {info?.version ?? ''}
            </span>
            <span className="muted">{t('Toplantı odası kapı ekranları. Ücretsiz ve açık kaynak, MIT lisansı.')}</span>
          </div>
          <a className="row button" href="https://badnite.tech" target="_blank" rel="noopener noreferrer">
            <span>{t('Geliştiren')}</span>
            <img className="maker" src="/badnite-tech.svg" alt="Badnite Tech" />
          </a>
          <a className="row button" href="https://github.com/Badnite-Tech-Games/roomcrow/blob/main/LICENSE" target="_blank" rel="noopener noreferrer">
            <span>{t('Lisans (MIT)')}</span>
            <span className="muted">GitHub</span>
          </a>
          <a className="row button" href="https://github.com/Badnite-Tech-Games/roomcrow" target="_blank" rel="noopener noreferrer">
            <span>{t('Kaynak kodu ve sürümler')}</span>
            <span className="muted">GitHub</span>
          </a>
        </div>
      </>
    ),
  }

  return (
    <main className="main">
      <header className="toolbar">
        <h1>{t('Ayarlar')}</h1>
      </header>
      <div className="content st-layout">
        <nav className="st-nav" aria-label={t('Ayarlar')}>
          {SECTIONS.map(([k, label, Icon]) => (
            <button key={k} className={`st-tab${sec === k ? ' on' : ''}`} aria-current={sec === k} onClick={() => setSec(k)}>
              <Icon size={15} /> {t(label)}
            </button>
          ))}
          <button className="st-tab danger" onClick={onLogout}>
            <LogOut size={15} /> {t('Oturumu kapat')}
          </button>
        </nav>
        <div className="st-body">{body[sec]}</div>
      </div>
    </main>
  )
}

/** Extra guest networks: name, SSID, password; saved on blur. */
function WifiList({ value, onChange }: { value: WifiNet[]; onChange: (v: WifiNet[]) => void }) {
  const [list, setList] = useState(value)
  const commit = (v: WifiNet[]) => (setList(v), onChange(v.filter((w) => w.ssid.trim())))
  const edit = (i: number, patch: Partial<WifiNet>) => setList((l) => l.map((w, j) => (j === i ? { ...w, ...patch } : w)))
  return (
    <div className="cm">
      {list.map((w, i) => (
        <div key={w.id} className="cm-row">
          <input className="field" maxLength={40} placeholder={t('Ad (ör. Etkinlik)')} value={w.name} onChange={(e) => edit(i, { name: e.target.value })} onBlur={() => commit(list)} />
          <input className="field" maxLength={32} placeholder={t('Ağ adı (SSID)')} value={w.ssid} onChange={(e) => edit(i, { ssid: e.target.value })} onBlur={() => commit(list)} />
          <input className="field" maxLength={63} placeholder={t('Şifre')} value={w.password} onChange={(e) => edit(i, { password: e.target.value })} onBlur={() => commit(list)} />
          <button type="button" className="icon-btn" aria-label={t('Sil')} onClick={() => commit(list.filter((_, j) => j !== i))}>
            <X size={14} />
          </button>
        </div>
      ))}
      {list.length < 10 && (
        <button type="button" className="btn small" onClick={() => setList([...list, { id: Math.random().toString(36).slice(2, 10).padEnd(8, '0'), name: '', ssid: '', password: '' }])}>
          <Plus size={14} /> {t('Ağ ekle')}
        </button>
      )}
    </div>
  )
}
