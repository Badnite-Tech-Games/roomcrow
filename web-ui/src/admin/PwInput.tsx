import { useState, type InputHTMLAttributes } from 'react'
import { Eye, EyeOff } from 'lucide-react'
import { t } from '../i18n'

/** Password input with a show/hide eye. Pass the usual input props; `className` goes on the input. */
export function PwInput({ className = 'field', ...p }: Omit<InputHTMLAttributes<HTMLInputElement>, 'type'>) {
  const [show, setShow] = useState(false)
  return (
    <span className="pw-wrap">
      <input {...p} className={className} type={show ? 'text' : 'password'} />
      <button type="button" className="pw-eye" tabIndex={-1} aria-label={show ? t('Gizle') : t('Göster')} title={show ? t('Gizle') : t('Göster')} onClick={() => setShow(!show)}>
        {show ? <EyeOff size={16} /> : <Eye size={16} />}
      </button>
    </span>
  )
}
