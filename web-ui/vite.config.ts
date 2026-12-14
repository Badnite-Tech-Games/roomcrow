import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

const server = 'https://localhost:8787'

export default defineConfig({
  plugins: [react()],
  // Preact's React-compatible core: same code, a fraction of the bytes for old kiosk tablets.
  resolve: {
    alias: [
      { find: /^react-dom\/client$/, replacement: 'preact/compat/client' },
      { find: /^react-dom$/, replacement: 'preact/compat' },
      { find: /^react$/, replacement: 'preact/compat' },
      { find: /^react\/jsx-runtime$/, replacement: 'preact/jsx-runtime' },
      { find: /^react\/jsx-dev-runtime$/, replacement: 'preact/jsx-dev-runtime' },
    ],
  },
  define: { __APP_VERSION__: JSON.stringify(process.env.npm_package_version ?? 'dev') },
  build: {
    // Old kiosk tablets: Android 7+ WebView / Chrome 80+.
    target: ['es2017', 'chrome80', 'safari13'],
    cssTarget: ['chrome80', 'safari13'],
  },
  server: {
    proxy: {
      '/api': { target: server, secure: false },
      '/ws': { target: server.replace('https', 'wss'), ws: true, secure: false },
    },
  },
})
