import { createNodeServer } from './node.ts';

const port = Number(process.env.PORT ?? 8080);
if (!Number.isSafeInteger(port) || port < 1 || port > 65535) throw new Error('invalid_port');
const server = createNodeServer({
  PUBLIC_ORIGIN: process.env.PUBLIC_ORIGIN ?? '',
  GOOGLE_CLIENT_ID: process.env.GOOGLE_CLIENT_ID,
  GOOGLE_CLIENT_SECRET: process.env.GOOGLE_CLIENT_SECRET,
  ALLOWED_GOOGLE_SUBS: process.env.ALLOWED_GOOGLE_SUBS,
  ALLOWED_GOOGLE_EMAILS: process.env.ALLOWED_GOOGLE_EMAILS,
  MICROSOFT_CLIENT_ID: process.env.MICROSOFT_CLIENT_ID,
  MICROSOFT_CLIENT_SECRET: process.env.MICROSOFT_CLIENT_SECRET,
  ALLOWED_MICROSOFT_SUBS: process.env.ALLOWED_MICROSOFT_SUBS,
  ALLOWED_MICROSOFT_EMAILS: process.env.ALLOWED_MICROSOFT_EMAILS,
  COOKIE_SEALING_KEY: process.env.COOKIE_SEALING_KEY ?? '',
  COOKIE_SEALING_KID: process.env.COOKIE_SEALING_KID,
  PREVIOUS_COOKIE_SEALING_KEYS: process.env.PREVIOUS_COOKIE_SEALING_KEYS,
  SESSION_TTL_SECONDS: process.env.SESSION_TTL_SECONDS,
  EXTRA_CONNECT_SRC: process.env.EXTRA_CONNECT_SRC,
}, { staticDirectory: process.env.WEB_STATIC_DIR ?? '../desktop/dist-web' });

server.listen(port, process.env.LISTEN_HOST ?? '0.0.0.0');
for (const signal of ['SIGTERM', 'SIGINT'] as const) {
  process.once(signal, () => { server.closeAllConnections(); server.close(); });
}
