import React, { useEffect, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { enable, disable } from '@tauri-apps/plugin-autostart';
import { FolderOpen, Keyboard, Moon, RefreshCw, Save, ShieldCheck, Sun, Video } from 'lucide-react';
import { api } from '../api';
import type {
  AppSettings,
  AudioDevice,
  FfmpegStatusDto,
  OutputImageFormat,
  RuntimeMetricsDto,
  ThemeMode,
} from '../types';

interface Props {
  settings: AppSettings;
  onSaveSettings: (next: AppSettings) => Promise<void>;
  onNotify: (msg: string) => void;
}

export const SettingsView: React.FC<Props> = ({ settings, onSaveSettings, onNotify }) => {
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [namePreview, setNamePreview] = useState('');
  const [ffmpeg, setFfmpeg] = useState<FfmpegStatusDto | null>(null);
  const [audioDevices, setAudioDevices] = useState<AudioDevice[]>([]);
  const [ocrLangs, setOcrLangs] = useState<string[]>([]);
  const [metrics, setMetrics] = useState<RuntimeMetricsDto | null>(null);

  useEffect(() => {
    setDraft(settings);
  }, [settings]);

  useEffect(() => {
    api.previewNamePattern(draft.file_name_pattern).then(setNamePreview).catch(() => {});
  }, [draft.file_name_pattern, draft.image_format]);

  const loadEnv = async () => {
    const [ff, langs, rt] = await Promise.all([
      api.findFfmpegStatus(),
      api.listOcrLanguages(),
      api.getRuntimeMetrics(),
    ]);
    setFfmpeg(ff);
    setOcrLangs(langs);
    setMetrics(rt);
    if (ff.available) {
      api.listAudioDevices().then(setAudioDevices).catch(() => {});
    }
  };

  useEffect(() => {
    loadEnv();
  }, []);

  const pickDirectory = async (field: 'screenshots_dir' | 'recordings_dir') => {
    const selected = await open({ directory: true, multiple: false });
    if (typeof selected === 'string') {
      setDraft({ ...draft, [field]: selected });
    }
  };

  const handleSave = async () => {
    try {
      if (draft.start_with_windows !== settings.start_with_windows) {
        if (draft.start_with_windows) await enable();
        else await disable();
      }
    } catch {
      // Autostart registration may be restricted in dev mode
    }
    await onSaveSettings(draft);
    onNotify('Settings saved & global shortcuts updated');
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-5 space-y-6 max-w-4xl">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-lg font-semibold">Settings & Diagnostics</h1>
          <p className="text-xs text-[var(--text-secondary)]">
            Configure paths, ShareX-compatible naming tokens, hotkeys, recording, OCR, and appearance
          </p>
        </div>
        <button
          onClick={handleSave}
          className="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-white text-xs font-medium cursor-pointer"
        >
          <Save className="w-3.5 h-3.5" />
          Save Changes
        </button>
      </div>

      {/* Appearance & Behavior */}
      <section className="p-4 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-4">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-muted)]">
          Appearance & Desktop Integration
        </h2>
        <div className="flex flex-wrap items-center gap-3">
          {(['dark', 'light'] as ThemeMode[]).map((t) => (
            <button
              key={t}
              onClick={() => setDraft({ ...draft, theme: t })}
              className={`inline-flex items-center gap-2 px-3 py-1.5 rounded-lg border text-xs capitalize cursor-pointer ${
                draft.theme === t
                  ? 'bg-[var(--accent-soft)] border-[var(--accent)] text-[var(--accent)] font-medium'
                  : 'bg-[var(--bg-elevated)] border-[var(--border-subtle)]'
              }`}
            >
              {t === 'dark' ? <Moon className="w-3.5 h-3.5" /> : <Sun className="w-3.5 h-3.5" />}
              {t} Theme
            </button>
          ))}
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-3 text-xs">
          <label className="flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={draft.minimize_to_tray}
              onChange={(e) => setDraft({ ...draft, minimize_to_tray: e.target.checked })}
            />
            Close button minimizes to system tray
          </label>
          <label className="flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={draft.start_with_windows}
              onChange={(e) => setDraft({ ...draft, start_with_windows: e.target.checked })}
            />
            Launch RustCapture at Windows startup
          </label>
          <label className="flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={draft.include_cursor}
              onChange={(e) => setDraft({ ...draft, include_cursor: e.target.checked })}
            />
            Include mouse cursor in still screenshots
          </label>
          <label className="flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={draft.auto_copy_upload_url}
              onChange={(e) => setDraft({ ...draft, auto_copy_upload_url: e.target.checked })}
            />
            Copy uploaded URL to clipboard automatically
          </label>
        </div>
      </section>

      {/* Output Paths & File Naming */}
      <section className="p-4 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-muted)]">
          Storage & Custom File Naming
        </h2>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          <div className="space-y-1">
            <span className="text-xs text-[var(--text-secondary)]">Screenshots Folder</span>
            <div className="flex gap-2">
              <input
                value={draft.screenshots_dir}
                onChange={(e) => setDraft({ ...draft, screenshots_dir: e.target.value })}
                className="flex-1 px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs font-mono-num"
              />
              <button
                onClick={() => pickDirectory('screenshots_dir')}
                className="p-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] cursor-pointer"
              >
                <FolderOpen className="w-4 h-4" />
              </button>
            </div>
          </div>

          <div className="space-y-1">
            <span className="text-xs text-[var(--text-secondary)]">Recordings Folder</span>
            <div className="flex gap-2">
              <input
                value={draft.recordings_dir}
                onChange={(e) => setDraft({ ...draft, recordings_dir: e.target.value })}
                className="flex-1 px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs font-mono-num"
              />
              <button
                onClick={() => pickDirectory('recordings_dir')}
                className="p-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] cursor-pointer"
              >
                <FolderOpen className="w-4 h-4" />
              </button>
            </div>
          </div>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
          <div className="md:col-span-2 space-y-1">
            <span className="text-xs text-[var(--text-secondary)]">
              File Name Pattern (%y, %mo, %d, %h, %mi, %s, %t, %pn, %width, %height, %i, %rn&#123;4&#125;)
            </span>
            <input
              value={draft.file_name_pattern}
              onChange={(e) => setDraft({ ...draft, file_name_pattern: e.target.value })}
              className="w-full px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs font-mono-num"
            />
            <div className="text-[11px] text-[var(--text-muted)] font-mono-num">
              Preview: <span className="text-[var(--accent)]">{namePreview}</span>
            </div>
          </div>
          <div className="space-y-1">
            <span className="text-xs text-[var(--text-secondary)]">Image Format</span>
            <select
              value={draft.image_format}
              onChange={(e) => setDraft({ ...draft, image_format: e.target.value as OutputImageFormat })}
              className="w-full px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs"
            >
              <option value="png">PNG (Lossless)</option>
              <option value="jpeg">JPEG ({draft.jpeg_quality}%)</option>
              <option value="webp">WebP</option>
              <option value="bmp">BMP</option>
            </select>
          </div>
        </div>
      </section>

      {/* Global Keyboard Shortcuts */}
      <section className="p-4 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
        <div className="flex items-center justify-between">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-muted)] flex items-center gap-1.5">
            <Keyboard className="w-3.5 h-3.5" />
            Global Keyboard Shortcuts
          </h2>
          <span className="text-[11px] text-[var(--text-muted)]">e.g. Ctrl+Shift+S, Alt+Shift+F</span>
        </div>

        <div className="space-y-2">
          {draft.hotkeys.map((hk, idx) => (
            <div
              key={hk.id}
              className="flex items-center justify-between gap-3 p-2.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)]"
            >
              <label className="flex items-center gap-2.5 text-xs font-medium cursor-pointer">
                <input
                  type="checkbox"
                  checked={hk.enabled}
                  onChange={(e) => {
                    const next = [...draft.hotkeys];
                    next[idx] = { ...hk, enabled: e.target.checked };
                    setDraft({ ...draft, hotkeys: next });
                  }}
                />
                {hk.label}
              </label>
              <input
                value={hk.accelerator}
                onChange={(e) => {
                  const next = [...draft.hotkeys];
                  next[idx] = { ...hk, accelerator: e.target.value };
                  setDraft({ ...draft, hotkeys: next });
                }}
                className="w-44 px-2.5 py-1 rounded bg-[var(--bg-canvas)] border border-[var(--border-subtle)] text-xs font-mono-num text-center"
              />
            </div>
          ))}
        </div>
      </section>

      {/* Recording & OCR */}
      <section className="p-4 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-muted)] flex items-center gap-1.5">
          <Video className="w-3.5 h-3.5" />
          FFmpeg Recording & Offline OCR
        </h2>

        <div className="p-2.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] flex items-center justify-between text-xs">
          <span>
            FFmpeg Status:{' '}
            {ffmpeg?.available ? (
              <span className="text-emerald-400 font-medium font-mono-num">{ffmpeg.path}</span>
            ) : (
              <span className="text-amber-400 font-medium">Not detected on PATH</span>
            )}
          </span>
          <button onClick={loadEnv} className="p-1 rounded hover:bg-[var(--bg-hover)] cursor-pointer">
            <RefreshCw className="w-3.5 h-3.5" />
          </button>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-3 text-xs">
          <label className="space-y-1">
            <span className="text-[var(--text-secondary)]">Video FPS</span>
            <input
              type="number"
              min={5}
              max={120}
              value={draft.recording_fps}
              onChange={(e) => setDraft({ ...draft, recording_fps: Number(e.target.value) })}
              className="w-full px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] font-mono-num"
            />
          </label>
          <label className="space-y-1">
            <span className="text-[var(--text-secondary)]">GIF FPS</span>
            <input
              type="number"
              min={5}
              max={50}
              value={draft.gif_fps}
              onChange={(e) => setDraft({ ...draft, gif_fps: Number(e.target.value) })}
              className="w-full px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] font-mono-num"
            />
          </label>
          <label className="space-y-1">
            <span className="text-[var(--text-secondary)]">Video Codec</span>
            <select
              value={draft.recording_codec}
              onChange={(e) => setDraft({ ...draft, recording_codec: e.target.value })}
              className="w-full px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)]"
            >
              <option value="libx264">H.264 (libx264)</option>
              <option value="libx265">HEVC (libx265)</option>
              <option value="h264_nvenc">NVIDIA NVENC (h264_nvenc)</option>
            </select>
          </label>
          <label className="space-y-1 md:col-span-2">
            <span className="text-[var(--text-secondary)]">DirectShow Audio Input</span>
            <select
              value={draft.recording_audio_device ?? ''}
              onChange={(e) =>
                setDraft({ ...draft, recording_audio_device: e.target.value || null })
              }
              className="w-full px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)]"
            >
              <option value="">No Audio (Silent)</option>
              {audioDevices.map((d) => (
                <option key={d.name} value={d.name}>
                  {d.name}
                </option>
              ))}
            </select>
          </label>
          <label className="space-y-1">
            <span className="text-[var(--text-secondary)]">Windows OCR Language</span>
            <select
              value={draft.ocr_language ?? ''}
              onChange={(e) => setDraft({ ...draft, ocr_language: e.target.value || null })}
              className="w-full px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)]"
            >
              <option value="">User Profile Default</option>
              {ocrLangs.map((l) => (
                <option key={l} value={l}>
                  {l}
                </option>
              ))}
            </select>
          </label>
        </div>
      </section>

      {/* Live Measured Diagnostics */}
      {metrics && (
        <section className="p-4 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
          <div className="flex items-center justify-between">
            <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-muted)] flex items-center gap-1.5">
              <ShieldCheck className="w-3.5 h-3.5" />
              Live Process Telemetry (Rust Host)
            </h2>
            <button onClick={loadEnv} className="text-xs text-[var(--accent)] hover:underline cursor-pointer">
              Refresh
            </button>
          </div>
          <div className="grid grid-cols-2 md:grid-cols-4 gap-3 text-xs">
            <div className="p-2.5 rounded-lg bg-[var(--bg-elevated)]">
              <div className="text-[var(--text-muted)]">Working Set RAM</div>
              <div className="text-sm font-semibold font-mono-num">{metrics.working_set_mb} MB</div>
            </div>
            <div className="p-2.5 rounded-lg bg-[var(--bg-elevated)]">
              <div className="text-[var(--text-muted)]">Private Bytes</div>
              <div className="text-sm font-semibold font-mono-num">{metrics.private_bytes_mb} MB</div>
            </div>
            <div className="p-2.5 rounded-lg bg-[var(--bg-elevated)]">
              <div className="text-[var(--text-muted)]">SQLite History DB</div>
              <div className="text-sm font-semibold font-mono-num">
                {(metrics.history_db_bytes / 1024).toFixed(1)} KB
              </div>
            </div>
            <div className="p-2.5 rounded-lg bg-[var(--bg-elevated)]">
              <div className="text-[var(--text-muted)]">Uptime</div>
              <div className="text-sm font-semibold font-mono-num">{metrics.uptime_secs}s</div>
            </div>
          </div>
          <div className="text-[11px] text-[var(--text-muted)] font-mono-num truncate">
            Config: {metrics.config_dir}
          </div>
        </section>
      )}
    </div>
  );
};
