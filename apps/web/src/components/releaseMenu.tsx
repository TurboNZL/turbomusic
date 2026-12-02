import { useNavigate } from 'react-router-dom';
import { ListPlus, Pencil, Star, Vault, FolderOutput, Trash2, GitMerge } from 'lucide-react';
import { newId, type AlbumData } from '@turbomusic/core';
import { useLibrary } from '../lib/derive.ts';
import type { Library } from '../lib/library.ts';
import { useEditor } from '../lib/editor.ts';
import { useStore } from '../lib/store.ts';
import { planMoveReleaseToNewAlbum } from '../lib/releaseOps.ts';
import type { MenuItem } from './Menu.tsx';

type Rel = Library['releases'][number];

/** Takes a release out of its album and gives it an album of its own (asks for the title first), then opens the new album. */
export function useMoveReleaseToNewAlbum() {
  const lib = useLibrary();
  const nav = useNavigate();
  return (r: Rel) => {
    const st = useStore.getState();
    const rawAlbum = st.rows.albums.get(r.albumId)?.data as AlbumData | undefined;
    const old = lib.albumById.get(r.albumId);
    if (!rawAlbum || !old) return;
    const title = window.prompt(`Move this release into its own album.\n\nName of the new album:`, r.named ? r.title : old.title)?.trim();
    if (!title) return;
    const albumId = newId();
    const plan = planMoveReleaseToNewAlbum(lib, r.id, albumId, title, (id) => st.rows.tracks.get(id)?.data as { albums?: { albumId: string; order: number }[] } | undefined, rawAlbum);
    if (!plan) return;
    if (plan.leavesEmpty && !confirm(`“${old.title}” has no other release, so it will be left with no releases. Move it anyway? (You can delete the empty album afterwards.)`)) return;
    st.put('albums', plan.album, albumId);
    st.patch('releases', r.id, plan.releasePatch);
    for (const t of plan.trackPatches) st.patch('tracks', t.id, { albums: t.albums, syncWithAlbumCredits: true });
    if (Object.keys(plan.oldAlbumPatch).length) st.patch('albums', old.id, plan.oldAlbumPatch);
    nav(`/albums/${albumId}`);
  };
}

/** The right-click menu of a release on the album page. `choose` shows it in the page; `isDefault` is whether it is the album's default. */
export function useReleaseMenuItems() {
  const edit = useEditor((s) => s.open);
  const patch = useStore((s) => s.patch);
  const remove = useStore((s) => s.remove);
  const move = useMoveReleaseToNewAlbum();
  return (r: Rel, o: { choose: () => void; isDefault: boolean }): MenuItem[] => [
    { label: 'Show this release', icon: <Star size={15} />, run: o.choose },
    { label: 'Edit release…', icon: <Pencil size={15} />, run: () => edit({ kind: 'release', id: r.id }) },
    ...(o.isDefault ? [] : [{ label: 'Make it the default release', icon: <Star size={15} />, run: () => patch('albums', r.albumId, { defaultReleaseId: r.id }) } as MenuItem]),
    { label: 'Add to an album playlist…', icon: <ListPlus size={15} />, run: () => edit({ kind: 'add-album-to-playlist', id: r.id }) },
    (r as { vault?: boolean }).vault
      ? { label: 'Not from the vault after all', icon: <Vault size={15} />, run: () => patch('releases', r.id, { vault: false }) }
      : { label: 'Mark as from the vault', icon: <Vault size={15} />, run: () => patch('releases', r.id, { vault: true }) },
    // a release of one song and a separate loose single of the same song: fold the loose one into this song (its same-titled copies are listed first)
    ...(r.trackIds.length === 1 ? [{ label: 'Merge a loose single into this song…', icon: <GitMerge size={15} />, run: () => edit({ kind: 'merge-with', id: `track:${r.trackIds[0]}` }) } as MenuItem] : []),
    { label: 'Move into its own new album…', icon: <FolderOutput size={15} />, run: () => move(r) },
    { separator: true },
    { label: 'Delete release…', icon: <Trash2 size={15} />, run: () => { if (confirm(`Delete the release “${r.title}”? Its songs stay in the album.`)) remove('releases', r.id); } },
  ];
}
