import { fileURLToPath, URL } from 'node:url';
import process from 'node:process';
import { createNodeServer } from '../../bff/src/node.ts';
import { environment } from '../../bff/test/fixture.mjs';

const server = createNodeServer(environment, { staticDirectory: fileURLToPath(new URL('../dist-web/', import.meta.url)) });
server.listen(Number(process.env.WEB_PORT ?? 1430), '127.0.0.1');
for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => { server.closeAllConnections(); server.close(); });
