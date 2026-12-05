import { createSocket, type Socket } from 'node:dgram';
import { networkInterfaces } from 'node:os';

/**
 * A tiny mDNS responder: it answers "who is turbomusic.local?" with this computer's home-network address, so every device on the Wi-Fi
 * can open http://turbomusic.local:47813 instead of a 192.168.x.x number. Windows, macOS, iOS, Linux (with systemd-resolved or avahi)
 * and Android 12 or newer (not on a VPN) resolve `.local` names through the system. It only ever answers A (IPv4) questions about its own
 * name; nothing else is announced or stored.
 */
export const MDNS_GROUP = '224.0.0.251', MDNS_PORT = 5353;
const TYPE_A = 1, TYPE_ANY = 255;

export interface Question { name: string; type: number }

/** the questions of an mDNS packet (a query has the response bit of the flags clear); names are lower case, without a trailing dot */
export function parseQuestions(buf: Buffer): Question[] {
  if (buf.length < 12 || (buf.readUInt16BE(2) & 0x8000) !== 0) return [];
  const count = buf.readUInt16BE(4);
  const out: Question[] = [];
  let at = 12;
  for (let q = 0; q < count; q++) {
    const labels: string[] = [];
    let jumped = false, p = at, hops = 0;
    for (;;) {
      if (p >= buf.length) return out;
      const len = buf[p];
      if (len === 0) { p++; break; }
      if ((len & 0xc0) === 0xc0) { // a pointer to an earlier name
        if (p + 1 >= buf.length || ++hops > 8) return out;
        const to = ((len & 0x3f) << 8) | buf[p + 1];
        if (!jumped) at = p + 2;
        jumped = true; p = to; continue;
      }
      if (p + 1 + len > buf.length) return out;
      labels.push(buf.toString('utf8', p + 1, p + 1 + len)); p += 1 + len;
    }
    if (!jumped) at = p;
    if (at + 4 > buf.length) return out;
    out.push({ name: labels.join('.').toLowerCase(), type: buf.readUInt16BE(at) });
    at += 4;
  }
  return out;
}

const nameBytes = (name: string) => Buffer.concat([...name.split('.').map((l) => Buffer.concat([Buffer.from([Buffer.byteLength(l)]), Buffer.from(l)])), Buffer.from([0])]);

/** a response that says `name` is at each address (the cache-flush bit is set so a changed address replaces the old one) */
export function buildAnswer(name: string, ips: string[], ttl = 120): Buffer {
  const head = Buffer.alloc(12);
  head.writeUInt16BE(0x8400, 2); head.writeUInt16BE(ips.length, 6);
  const n = nameBytes(name);
  const records = ips.map((ip) => {
    const r = Buffer.alloc(10 + 4);
    r.writeUInt16BE(TYPE_A, 0); r.writeUInt16BE(0x8001, 2); r.writeUInt32BE(ttl, 4); r.writeUInt16BE(4, 8);
    ip.split('.').forEach((o, i) => r.writeUInt8(Number(o) & 255, 10 + i));
    return Buffer.concat([n, r]);
  });
  return Buffer.concat([head, ...records]);
}

/** a question for `name` (used to find out whether another computer already has the name) */
export function buildQuery(name: string): Buffer {
  const head = Buffer.alloc(12); head.writeUInt16BE(1, 4);
  const tail = Buffer.alloc(4); tail.writeUInt16BE(TYPE_A, 0); tail.writeUInt16BE(1, 2);
  return Buffer.concat([head, nameBytes(name), tail]);
}

/** the addresses of this computer on a home network (not loopback, link-local, Docker bridges or VPNs) */
export function homeAddresses(ifaces: ReturnType<typeof networkInterfaces> = networkInterfaces()): string[] {
  const out: string[] = [];
  for (const [name, list] of Object.entries(ifaces)) {
    if (/^(docker|br-|veth|virbr|lo$|tailscale|zt|utun)/i.test(name)) continue;
    for (const a of list ?? []) if (a.family === 'IPv4' && !a.internal && !a.address.startsWith('169.254.')) out.push(a.address);
  }
  return out;
}

/** the name this server announced (without ".local"), for the status page; null while off */
export const mdnsState: { name: string | null } = { name: null };

export interface Mdns { name: string; close(): void }

/** Start answering for `<name>.local`. Resolves to null when the network will not allow it (no multicast, port taken), which is never an error for the server. */
export async function startMdns(preferred: string, o: { ips?: () => string[]; log?: (m: string) => void; loopback?: boolean } = {}): Promise<Mdns | null> {
  const ips = o.ips ?? homeAddresses;
  let sock: Socket;
  try {
    sock = createSocket({ type: 'udp4', reuseAddr: true });
    await new Promise<void>((ok, bad) => { sock.once('error', bad); sock.bind(MDNS_PORT, () => { sock.off('error', bad); ok(); }); });
    sock.addMembership(MDNS_GROUP); sock.setMulticastTTL(255); sock.setMulticastLoopback(o.loopback === true);
  } catch (e) { o.log?.(`mDNS is off: ${(e as Error).message}`); return null; }
  sock.on('error', () => undefined);

  // is the name taken by another computer? ask, and listen briefly for an answer that is not one of our own addresses
  const taken = (name: string) => new Promise<boolean>((done) => {
    const mine = new Set(ips());
    const on = (msg: Buffer, from: { address: string }) => {
      if ((msg.length > 2 && (msg.readUInt16BE(2) & 0x8000)) && !mine.has(from.address) && msg.includes(nameBytes(`${name}.local`))) { sock.off('message', on); clearTimeout(t); done(true); }
    };
    const t = setTimeout(() => { sock.off('message', on); done(false); }, 600);
    sock.on('message', on);
    sock.send(buildQuery(`${name}.local`), MDNS_PORT, MDNS_GROUP);
  });
  let name = preferred;
  for (let n = 2; n < 6 && await taken(name); n++) name = `${preferred}-${n}`;

  const full = `${name}.local`;
  const answer = () => { const a = ips(); if (a.length) sock.send(buildAnswer(full, a), MDNS_PORT, MDNS_GROUP); };
  sock.on('message', (msg) => { if (parseQuestions(msg).some((q) => q.name === full && (q.type === TYPE_A || q.type === TYPE_ANY))) answer(); });
  answer(); const again = setTimeout(answer, 1000); // the standard announcement is sent twice
  mdnsState.name = name;
  o.log?.(`Reachable as http://${full}`);
  return { name, close: () => { clearTimeout(again); mdnsState.name = null; try { sock.dropMembership(MDNS_GROUP); } catch { /* closed */ } sock.close(); } };
}
