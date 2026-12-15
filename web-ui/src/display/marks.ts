// Door-side adapter over the shared catalogue in ../presets: what the screen needs to draw a notice, marking or sign.
import { AlertTriangle, ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Info } from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { locale } from '../i18n'
import { CLASS_STYLE, classDef, ICONS, noticeDef, parseNotice, wayKind, WAY_DIRS } from '../presets'

const lang = () => (locale().startsWith('tr') ? 'tr' : 'en')

/** "catering@12:30" carries a time; the label itself never includes it (the chip shows it apart). */
export function notice(raw: string) {
  const { key, param } = parseNotice(raw)
  const d = noticeDef(key)
  return { key, time: param || undefined, Icon: (d && ICONS[d.icon]) || Info, label: d ? d[lang()] : key.replace(/_/g, ' '), tone: d?.tone ?? 'info', gone: !d && key.startsWith('x_'), hot: key === 'do_not_disturb' || key === 'door_closed' }
}

export function classification(key: string) {
  const c = classDef(key)
  const st = c ? CLASS_STYLE[c.color] : { bg: '#374151', fg: '#fff' }
  return { label: (c ? c[lang()] : key.replace(/_/g, ' ')).toUpperCase(), bg: st.bg, fg: st.fg }
}

const ARROW: Record<string, LucideIcon> = { left: ArrowLeft, right: ArrowRight, up: ArrowUp, down: ArrowDown, straight: ArrowUp }
export function way(k: string, a: string) {
  const w = wayKind(k)
  return { Icon: (w && ICONS[w.icon]) || AlertTriangle, label: w ? w[lang()] : k, Arrow: ARROW[a] ?? WAY_DIRS.find((d) => d.key === a)?.icon ?? ArrowUp }
}
