import { fileURLToPath } from 'node:url'

export const root = fileURLToPath(new URL('../../', import.meta.url))

/** The web app as the tests build it. `web/dist` may be in use by an Avarx. */
export const app = `${root}target/e2e`
