import { serve } from '@hono/node-server';
import type { Config } from './config.ts';
import { Store } from './db.ts';
import { createApp } from './app.ts';
import { Soloist } from './soloist.ts';
import { startMdns, type Mdns } from './mdns.ts';

export interface Running { config: Config; store: Store; port: number; close(): Promise<void> }

/**
 * Open the library and start listening. Used by the command line (index.ts) and by the desktop app, which runs the same
 * server inside Electron. Resolves once the port is bound; rejects (EADDRINUSE etc.) if it cannot be.
 */
export function startServer(config: Config): Promise<Running> {
  const store = new Store(config.dataDir);
  const soloist = new Soloist(config.dataDir, { ffmpegDir: config.ffmpegDir });
  const app = createApp(config, store, undefined, undefined, undefined, undefined, undefined, undefined, undefined, soloist);
  soloist.autoStart();
  // announce <name>.local on the home network (only when the server listens beyond this computer; off with TURBOMUSIC_MDNS=0)
  let mdns: Mdns | null = null;
  const wantMdns = process.env.TURBOMUSIC_MDNS !== '0' && !/^(127\.|localhost|::1)/.test(config.host);
  return new Promise((resolve, reject) => {
    const server = serve({ fetch: app.fetch, port: config.port, hostname: config.host }, (info) => {
      if (wantMdns) void startMdns((process.env.TURBOMUSIC_MDNS_NAME || 'turbomusic').toLowerCase().replace(/[^a-z0-9-]/g, '') || 'turbomusic', { log: (m) => console.log(m) }).then((m) => { mdns = m; });
      resolve({
        config, store, port: info.port,
        close: () => new Promise<void>((done) => { mdns?.close(); void soloist.stop(); soloist.beam.close(); server.close(() => { store.close(); done(); }); (server as unknown as { closeAllConnections?: () => void }).closeAllConnections?.(); }),
      });
    });
    server.on('error', (e) => { store.close(); reject(e); });
  });
}
