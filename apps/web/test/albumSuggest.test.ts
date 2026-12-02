import { describe, expect, it } from 'vitest';
import { suggestAlbums } from '../src/lib/albumSuggest.ts';

const album = (id: string, lead: string, date: string | null, trackIds: string[] = []) => ({ id, title: id, leads: [{ id: lead }], releaseDate: date, trackIds, cover: null });
describe('suggestAlbums', () => {
  it('lists the artist\'s albums nearest in time first and skips ones the song is on', () => {
    const lib = { albums: [album('far', 'a', '2010-01-01'), album('near', 'a', '2019-05-01'), album('other', 'b', '2019-05-01'), album('has', 'a', '2019-06-01', ['t']), album('undated', 'a', null)] } as never;
    const out = suggestAlbums(lib, { id: 't', leads: [{ id: 'a' }], releaseDate: '2019-03-01' });
    expect(out.map((x) => x.id)).toEqual(['near', 'far', 'undated']);
  });
  it('suggests nothing for a song with no lead artist', () => {
    expect(suggestAlbums({ albums: [album('x', 'a', null)] } as never, { id: 't', leads: [], releaseDate: null })).toEqual([]);
  });
});
