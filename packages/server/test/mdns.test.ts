import { describe, expect, it } from 'vitest';
import { buildAnswer, buildQuery, homeAddresses, parseQuestions } from '../src/mdns.ts';

describe('mdns', () => {
  it('reads the name and type of a question', () => {
    expect(parseQuestions(buildQuery('TurboMusic.local'))).toEqual([{ name: 'turbomusic.local', type: 1 }]);
  });
  it('does not treat an answer as a question', () => {
    expect(parseQuestions(buildAnswer('turbomusic.local', ['192.168.1.20']))).toEqual([]);
  });
  it('builds an A record answer with the address', () => {
    const a = buildAnswer('turbomusic.local', ['192.168.1.20']);
    expect(a.readUInt16BE(6)).toBe(1);
    expect(a.subarray(a.length - 4)).toEqual(Buffer.from([192, 168, 1, 20]));
  });
  it('survives junk and compressed names', () => {
    expect(parseQuestions(Buffer.from([1, 2, 3]))).toEqual([]);
    const q = Buffer.concat([Buffer.from([0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0]), Buffer.from([4, ...Buffer.from('mine'), 5, ...Buffer.from('local'), 0, 0, 1, 0, 1]), Buffer.from([0xc0, 12, 0, 1, 0, 1])]);
    expect(parseQuestions(q).map((x) => x.name)).toEqual(['mine.local', 'mine.local']);
  });
  it('leaves loopback, link-local and container names out of the addresses', () => {
    const ifs = { lo: [{ family: 'IPv4', address: '127.0.0.1', internal: true }], docker0: [{ family: 'IPv4', address: '172.17.0.1', internal: false }], wlan0: [{ family: 'IPv4', address: '192.168.1.5', internal: false }, { family: 'IPv4', address: '169.254.3.3', internal: false }] };
    expect(homeAddresses(ifs as never)).toEqual(['192.168.1.5']);
  });
});
