import solid from '@solidjs/vite-plugin'
import tailwindcss from '@tailwindcss/vite'
import { tanstackRouter } from '@tanstack/router-plugin/vite'
import { defineConfig } from 'vite'

const server = process.env.AVARX_SERVER ?? 'http://127.0.0.1:8900'

export default defineConfig(({ mode }) => ({
  plugins: [
    tanstackRouter({ target: 'solid', autoCodeSplitting: true, quoteStyle: 'single' }),
    solid(),
    tailwindcss(),
  ],
  resolve: { alias: { '~': new URL('./src', import.meta.url).pathname } },
  // Its Solid parts must share one copy of the core.
  optimizeDeps: { exclude: ['@ui-sdk/core'] },
  build: {
    target: 'es2024',
    // The security policy allows no fonts inside of styles.
    assetsInlineLimit: 0,
    // Readable names in what the browser tests report.
    minify: mode === 'production',
    rolldownOptions: {
      output: {
        // Libraries change less often than the app, so browsers keep them longer.
        codeSplitting: {
          groups: [
            { name: 'framework', test: /node_modules.*(solid-js|@solidjs|@tanstack)/ },
            { name: 'scenery', test: /node_modules.three/ },
            { name: 'text', test: /node_modules.marked/ },
            { name: 'interface', test: /node_modules/ },
          ],
        },
      },
    },
  },
  server: {
    port: 5190,
    proxy: { '/api': server, '/mcp': server },
  },
}))
