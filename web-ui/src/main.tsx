import { lazy, Suspense } from 'react'
import { createRoot } from 'react-dom/client'
import './styles.css'

// Separate chunks: a kiosk downloads only the door screen, never the admin panel.
const Admin = lazy(() => import('./admin/Admin'))
const Display = lazy(() => import('./display/Display'))

const isDisplay = location.pathname.startsWith('/display')
document.documentElement.classList.toggle('is-display', isDisplay)
createRoot(document.getElementById('root')!).render(<Suspense fallback={null}>{isDisplay ? <Display /> : <Admin />}</Suspense>)
