import React, { useEffect, useMemo, useState } from 'react';
import {
  Clipboard,
  ExternalLink,
  FileText,
  FolderOpen,
  LayoutGrid,
  List,
  Pencil,
  Search,
  Star,
  Trash2,
  Upload,
} from 'lucide-react';
import { api } from '../api';
import type { HistoryItem, UploaderProfile } from '../types';

interface Props {
  items: HistoryItem[];
  uploaders: UploaderProfile[];
  onRefresh: (search?: string) => void;
  onOpenInEditor: (item: HistoryItem) => void;
  onNotify: (msg: string) => void;
}

export const HistoryView: React.FC<Props> = ({
  items,
  uploaders,
  onRefresh,
  onOpenInEditor,
  onNotify,
}) => {
  const [search, setSearch] = useState('');
  const [filter, setFilter] = useState<'all' | 'image' | 'video' | 'favorite' | 'ocr'>('all');
  const [viewMode, setViewMode] = useState<'grid' | 'list'>('grid');
  const [selected, setSelected] = useState<HistoryItem | null>(null);
  const [thumbs, setThumbs] = useState<Record<number, string>>({});
  const [selectedUploader, setSelectedUploader] = useState<string>(uploaders[0]?.id ?? '');
  const [ocrBusy, setOcrBusy] = useState(false);
  const [uploadBusy, setUploadBusy] = useState(false);

  useEffect(() => {
    if (!selectedUploader && uploaders.length > 0) {
      setSelectedUploader(uploaders[0].id);
    }
  }, [uploaders, selectedUploader]);

  useEffect(() => {
    const timer = setTimeout(() => onRefresh(search), 180);
    return () => clearTimeout(timer);
  }, [search]);

  useEffect(() => {
    let active = true;
    const load = async () => {
      for (const item of items.slice(0, 48)) {
        if (item.media_type === 'image' && item.file_path && !thumbs[item.id]) {
          try {
            const url = await api.readImageDataUrl(item.file_path);
            if (active) setThumbs((p) => ({ ...p, [item.id]: url }));
          } catch {
            // Skip missing files
          }
        }
      }
    };
    load();
    return () => {
      active = false;
    };
  }, [items]);

  const filtered = useMemo(() => {
    return items.filter((it) => {
      if (filter === 'image') return it.media_type === 'image';
      if (filter === 'video') return it.media_type === 'video' || it.media_type === 'gif';
      if (filter === 'favorite') return it.favorite;
      if (filter === 'ocr') return Boolean(it.ocr_text && it.ocr_text.trim().length > 0);
      return true;
    });
  }, [items, filter]);

  const formatBytes = (b: number) => {
    if (b < 1024) return `${b} B`;
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} KB`;
    return `${(b / (1024 * 1024)).toFixed(2)} MB`;
  };

  const handleRunOcr = async (item: HistoryItem) => {
    if (!item.file_path) return;
    setOcrBusy(true);
    try {
      const res = await api.runOcrOnHistory(item.id, item.file_path);
      const updated = { ...item, ocr_text: res.text };
      setSelected(updated);
      onRefresh(search);
      onNotify(res.text ? `OCR extracted ${res.lines.length} lines (${res.language})` : 'No text detected');
    } catch (e) {
      onNotify(`OCR failed: ${String(e)}`);
    } finally {
      setOcrBusy(false);
    }
  };

  const handleUpload = async (item: HistoryItem) => {
    if (!item.file_path || !selectedUploader) return;
    setUploadBusy(true);
    try {
      const out = await api.uploadHistoryItem(item.id, item.file_path, selectedUploader);
      setSelected({ ...item, host: out.host, url: out.url, deletion_url: out.deletion_url });
      onRefresh(search);
      onNotify(`Uploaded to ${out.host} (URL copied)`);
    } catch (e) {
      onNotify(`Upload failed: ${String(e)}`);
    } finally {
      setUploadBusy(false);
    }
  };

  return (
    <div className="h-full flex overflow-hidden">
      {/* Main list/grid */}
      <div className="flex-1 flex flex-col min-w-0 overflow-hidden">
        <div className="px-5 py-3.5 border-b border-[var(--border-subtle)] flex flex-wrap items-center justify-between gap-3">
          <div className="relative flex-1 min-w-[220px] max-w-md">
            <Search className="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2 text-[var(--text-muted)]" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search filename, window title, OCR text, URL..."
              className="w-full pl-8 pr-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs focus:outline-none focus:border-[var(--accent)]"
            />
          </div>

          <div className="flex items-center gap-1.5">
            {(['all', 'image', 'video', 'favorite', 'ocr'] as const).map((tab) => (
              <button
                key={tab}
                onClick={() => setFilter(tab)}
                className={`px-2.5 py-1 rounded-md text-xs capitalize cursor-pointer ${
                  filter === tab
                    ? 'bg-[var(--accent-soft)] text-[var(--accent)] font-medium'
                    : 'text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)]'
                }`}
              >
                {tab === 'ocr' ? 'With OCR' : tab}
              </button>
            ))}
          </div>

          <div className="flex items-center gap-1 bg-[var(--bg-elevated)] p-0.5 rounded-lg border border-[var(--border-subtle)]">
            <button
              onClick={() => setViewMode('grid')}
              aria-label="Grid view"
              className={`p-1.5 rounded cursor-pointer ${
                viewMode === 'grid' ? 'bg-[var(--bg-surface)] text-[var(--text-primary)]' : 'text-[var(--text-muted)]'
              }`}
            >
              <LayoutGrid className="w-3.5 h-3.5" />
            </button>
            <button
              onClick={() => setViewMode('list')}
              aria-label="List view"
              className={`p-1.5 rounded cursor-pointer ${
                viewMode === 'list' ? 'bg-[var(--bg-surface)] text-[var(--text-primary)]' : 'text-[var(--text-muted)]'
              }`}
            >
              <List className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        <div className="flex-1 overflow-y-auto p-5">
          {filtered.length === 0 ? (
            <div className="h-full flex items-center justify-center text-xs text-[var(--text-muted)]">
              No matching history entries found.
            </div>
          ) : viewMode === 'grid' ? (
            <div className="grid grid-cols-2 md:grid-cols-3 xl:grid-cols-4 gap-3.5">
              {filtered.map((item) => (
                <div
                  key={item.id}
                  onClick={() => setSelected(item)}
                  className={`rounded-xl border overflow-hidden cursor-pointer transition ${
                    selected?.id === item.id
                      ? 'border-[var(--accent)] bg-[var(--bg-elevated)]'
                      : 'border-[var(--border-subtle)] bg-[var(--bg-surface)] hover:border-[var(--border-strong)]'
                  }`}
                >
                  <div className="h-32 bg-[var(--bg-elevated)] relative flex items-center justify-center overflow-hidden">
                    {thumbs[item.id] ? (
                      <img src={thumbs[item.id]} alt={item.file_name} className="w-full h-full object-cover" />
                    ) : (
                      <span className="text-[11px] font-mono-num uppercase text-[var(--text-muted)]">
                        {item.media_type}
                      </span>
                    )}
                    {item.favorite && (
                      <Star className="w-3.5 h-3.5 text-amber-400 fill-amber-400 absolute top-2 right-2" />
                    )}
                  </div>
                  <div className="p-2.5 space-y-1">
                    <div className="text-xs font-medium truncate">{item.file_name}</div>
                    <div className="flex items-center justify-between text-[11px] text-[var(--text-muted)] font-mono-num">
                      <span>{item.width > 0 ? `${item.width}×${item.height}` : item.media_type}</span>
                      <span>{formatBytes(item.file_size_bytes)}</span>
                    </div>
                  </div>
                </div>
              ))}
            </div>
          ) : (
            <div className="space-y-1.5">
              {filtered.map((item) => (
                <div
                  key={item.id}
                  onClick={() => setSelected(item)}
                  className={`px-3.5 py-2.5 rounded-lg border flex items-center justify-between gap-4 cursor-pointer ${
                    selected?.id === item.id
                      ? 'border-[var(--accent)] bg-[var(--bg-elevated)]'
                      : 'border-[var(--border-subtle)] bg-[var(--bg-surface)] hover:border-[var(--border-strong)]'
                  }`}
                >
                  <div className="min-w-0 flex-1">
                    <div className="text-xs font-medium truncate">{item.file_name}</div>
                    <div className="text-[11px] text-[var(--text-secondary)] truncate">
                      {item.window_title || item.capture_mode} · {new Date(item.created_at).toLocaleString()}
                    </div>
                  </div>
                  <div className="text-[11px] font-mono-num text-[var(--text-muted)] shrink-0">
                    {item.width > 0 ? `${item.width}×${item.height}` : item.media_type} · {formatBytes(item.file_size_bytes)}
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* Inspector sidebar */}
      {selected && (
        <aside className="w-80 border-l border-[var(--border-subtle)] bg-[var(--bg-surface)] flex flex-col overflow-y-auto p-4 space-y-4 shrink-0">
          <div className="flex items-start justify-between gap-2">
            <div className="min-w-0">
              <div className="text-xs font-semibold truncate">{selected.file_name}</div>
              <div className="text-[11px] text-[var(--text-muted)]">
                {new Date(selected.created_at).toLocaleString()}
              </div>
            </div>
            <button
              onClick={async () => {
                const fav = await api.toggleHistoryFavorite(selected.id);
                setSelected({ ...selected, favorite: fav });
                onRefresh(search);
              }}
              className="p-1.5 rounded-lg hover:bg-[var(--bg-elevated)] cursor-pointer"
              title="Toggle favorite"
            >
              <Star
                className={`w-4 h-4 ${
                  selected.favorite ? 'text-amber-400 fill-amber-400' : 'text-[var(--text-muted)]'
                }`}
              />
            </button>
          </div>

          {thumbs[selected.id] && (
            <div className="rounded-lg overflow-hidden border border-[var(--border-subtle)] bg-[var(--bg-elevated)]">
              <img src={thumbs[selected.id]} alt={selected.file_name} className="w-full max-h-48 object-contain" />
            </div>
          )}

          <div className="grid grid-cols-2 gap-2 text-[11px]">
            <div className="p-2 rounded bg-[var(--bg-elevated)]">
              <div className="text-[var(--text-muted)]">Dimensions</div>
              <div className="font-mono-num font-medium">
                {selected.width > 0 ? `${selected.width} × ${selected.height}` : selected.media_type}
              </div>
            </div>
            <div className="p-2 rounded bg-[var(--bg-elevated)]">
              <div className="text-[var(--text-muted)]">File Size</div>
              <div className="font-mono-num font-medium">{formatBytes(selected.file_size_bytes)}</div>
            </div>
          </div>

          {/* Primary actions */}
          <div className="grid grid-cols-2 gap-2">
            {selected.media_type === 'image' && selected.file_path && (
              <>
                <button
                  onClick={() => onOpenInEditor(selected)}
                  className="inline-flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-white text-xs font-medium cursor-pointer"
                >
                  <Pencil className="w-3.5 h-3.5" />
                  Annotate
                </button>
                <button
                  onClick={async () => {
                    await api.copyHistoryImage(selected.file_path);
                    onNotify('Image copied to clipboard');
                  }}
                  className="inline-flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] hover:border-[var(--border-strong)] text-xs font-medium cursor-pointer"
                >
                  <Clipboard className="w-3.5 h-3.5" />
                  Copy Image
                </button>
              </>
            )}
            {selected.file_path && (
              <button
                onClick={() => api.revealInExplorer(selected.file_path)}
                className="inline-flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] hover:border-[var(--border-strong)] text-xs font-medium cursor-pointer"
              >
                <FolderOpen className="w-3.5 h-3.5" />
                Explorer
              </button>
            )}
            <button
              onClick={async () => {
                await api.deleteHistoryItem(selected.id, false);
                setSelected(null);
                onRefresh(search);
                onNotify('Removed from history');
              }}
              className="inline-flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] hover:border-red-500/60 text-red-400 text-xs font-medium cursor-pointer"
            >
              <Trash2 className="w-3.5 h-3.5" />
              Remove
            </button>
          </div>

          {/* OCR Section */}
          {selected.media_type === 'image' && selected.file_path && (
            <div className="space-y-2 pt-2 border-t border-[var(--border-subtle)]">
              <div className="flex items-center justify-between">
                <span className="text-xs font-semibold">Offline OCR</span>
                <div className="flex items-center gap-1.5">
                  {selected.ocr_text && (
                    <button
                      onClick={async () => {
                        await api.copyText(selected.ocr_text || '');
                        onNotify('OCR text copied');
                      }}
                      className="text-[11px] text-[var(--accent)] hover:underline cursor-pointer"
                    >
                      Copy text
                    </button>
                  )}
                  <button
                    disabled={ocrBusy}
                    onClick={() => handleRunOcr(selected)}
                    className="inline-flex items-center gap-1 px-2 py-1 rounded bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-[11px] hover:border-[var(--accent)] cursor-pointer disabled:opacity-50"
                  >
                    <FileText className="w-3 h-3" />
                    {ocrBusy ? 'Reading...' : selected.ocr_text ? 'Re-scan' : 'Extract Text'}
                  </button>
                </div>
              </div>
              {selected.ocr_text && (
                <pre className="p-2.5 rounded-lg bg-[var(--bg-canvas)] border border-[var(--border-subtle)] text-[11px] whitespace-pre-wrap max-h-36 overflow-y-auto font-mono-num">
                  {selected.ocr_text}
                </pre>
              )}
            </div>
          )}

          {/* Upload Section */}
          {selected.file_path && (
            <div className="space-y-2 pt-2 border-t border-[var(--border-subtle)]">
              <div className="text-xs font-semibold">Upload</div>
              {uploaders.length === 0 ? (
                <div className="text-[11px] text-[var(--text-muted)]">
                  Add an uploader in Workflows & Uploaders to upload captures.
                </div>
              ) : (
                <div className="flex items-center gap-2">
                  <select
                    value={selectedUploader}
                    onChange={(e) => setSelectedUploader(e.target.value)}
                    className="flex-1 bg-[var(--bg-elevated)] border border-[var(--border-subtle)] rounded-lg px-2 py-1.5 text-xs"
                  >
                    {uploaders.map((u) => (
                      <option key={u.id} value={u.id}>
                        {u.name}
                      </option>
                    ))}
                  </select>
                  <button
                    disabled={uploadBusy}
                    onClick={() => handleUpload(selected)}
                    className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] hover:border-[var(--accent)] text-xs font-medium cursor-pointer disabled:opacity-50"
                  >
                    <Upload className="w-3.5 h-3.5" />
                    {uploadBusy ? '...' : 'Send'}
                  </button>
                </div>
              )}
              {selected.url && (
                <div className="flex items-center justify-between gap-2 p-2 rounded bg-[var(--bg-canvas)] border border-[var(--border-subtle)]">
                  <span className="text-[11px] truncate text-[var(--accent)]">{selected.url}</span>
                  <button
                    onClick={async () => {
                      await api.copyText(selected.url || '');
                      onNotify('URL copied');
                    }}
                    className="p-1 rounded hover:bg-[var(--bg-elevated)] cursor-pointer shrink-0"
                    title="Copy URL"
                  >
                    <ExternalLink className="w-3.5 h-3.5" />
                  </button>
                </div>
              )}
            </div>
          )}
        </aside>
      )}
    </div>
  );
};
