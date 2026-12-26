import React, { useEffect, useState } from 'react';
import {
  AppWindow,
  Camera,
  Check,
  Clipboard,
  Crop,
  FileText,
  Film,
  FolderOpen,
  Monitor,
  Pencil,
  RefreshCw,
  ScrollText,
  Square,
  Upload,
  Video,
} from 'lucide-react';
import { api } from '../api';
import type {
  AfterCaptureStep,
  AppSettings,
  HistoryItem,
  RecordingStatus,
  WindowInfo,
} from '../types';

interface Props {
  settings: AppSettings;
  recent: HistoryItem[];
  recordingStatus: RecordingStatus;
  busyLabel: string | null;
  onUpdateSettings: (next: AppSettings) => void;
  onOpenInEditor: (item: HistoryItem) => void;
  onSelectHistory: () => void;
  onAction: (label: string, fn: () => Promise<void>) => void;
}

export const CaptureDashboard: React.FC<Props> = ({
  settings,
  recent,
  recordingStatus,
  busyLabel,
  onUpdateSettings,
  onOpenInEditor,
  onSelectHistory,
  onAction,
}) => {
  const [windows, setWindows] = useState<WindowInfo[]>([]);
  const [selectedHwnd, setSelectedHwnd] = useState<number | ''>('');
  const [thumbs, setThumbs] = useState<Record<number, string>>({});

  const refreshWindows = async () => {
    try {
      const list = await api.listOpenWindows();
      setWindows(list);
      if (list.length > 0 && selectedHwnd === '') {
        setSelectedHwnd(list[0].handle);
      }
    } catch {
      setWindows([]);
    }
  };

  useEffect(() => {
    refreshWindows();
  }, []);

  useEffect(() => {
    let active = true;
    const loadThumbs = async () => {
      for (const item of recent.slice(0, 6)) {
        if (item.media_type === 'image' && item.file_path && !thumbs[item.id]) {
          try {
            const url = await api.readImageDataUrl(item.file_path);
            if (active) {
              setThumbs((prev) => ({ ...prev, [item.id]: url }));
            }
          } catch {
            // File may have been moved
          }
        }
      }
    };
    loadThumbs();
    return () => {
      active = false;
    };
  }, [recent]);

  const shortcutFor = (action: string) =>
    settings.hotkeys.find((h) => h.action === action && h.enabled)?.accelerator;

  const toggleSettingFlag = (
    key:
      | 'open_editor_after_capture'
      | 'auto_copy_to_clipboard'
      | 'auto_save_to_file'
      | 'auto_run_ocr_on_capture'
      | 'auto_upload_after_capture'
  ) => {
    const next = { ...settings, [key]: !settings[key] };
    // Sync active workflow steps when toggled from the dashboard strip
    const steps: AfterCaptureStep[] = [];
    if (next.open_editor_after_capture) steps.push('annotate');
    if (next.auto_copy_to_clipboard) steps.push('copy_to_clipboard');
    if (next.auto_save_to_file) steps.push('save_to_file');
    if (next.auto_run_ocr_on_capture) steps.push('run_ocr');
    if (next.auto_upload_after_capture) steps.push('upload');
    next.workflows = next.workflows.map((wf) =>
      wf.id === next.active_workflow_id ? { ...wf, steps } : wf
    );
    onUpdateSettings(next);
  };

  const pipelineFlags: Array<{
    key:
      | 'open_editor_after_capture'
      | 'auto_copy_to_clipboard'
      | 'auto_save_to_file'
      | 'auto_run_ocr_on_capture'
      | 'auto_upload_after_capture';
    label: string;
    icon: React.ReactNode;
  }> = [
    { key: 'open_editor_after_capture', label: 'Annotate', icon: <Pencil className="w-3.5 h-3.5" /> },
    { key: 'auto_copy_to_clipboard', label: 'Copy Image', icon: <Clipboard className="w-3.5 h-3.5" /> },
    { key: 'auto_save_to_file', label: 'Save File', icon: <FolderOpen className="w-3.5 h-3.5" /> },
    { key: 'auto_run_ocr_on_capture', label: 'OCR Text', icon: <FileText className="w-3.5 h-3.5" /> },
    { key: 'auto_upload_after_capture', label: 'Upload', icon: <Upload className="w-3.5 h-3.5" /> },
  ];

  const formatElapsed = (ms: number) => {
    const total = Math.floor(ms / 1000);
    const m = Math.floor(total / 60);
    const s = total % 60;
    return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-5 space-y-6">
      {/* Header & Live Recording Pill */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-lg font-semibold tracking-tight">Capture Studio</h1>
          <p className="text-xs text-[var(--text-secondary)]">
            Native Win32 DWM/GDI capture, offline OCR, and deterministic post-capture workflows
          </p>
        </div>

        {recordingStatus.is_recording ? (
          <div className="flex items-center gap-3 px-3.5 py-2 rounded-lg bg-red-500/15 border border-red-500/40">
            <span className="w-2.5 h-2.5 rounded-full bg-red-500 animate-pulse" />
            <span className="text-xs font-medium font-mono-num">
              REC {recordingStatus.format?.toUpperCase()} · {formatElapsed(recordingStatus.elapsed_ms)}
            </span>
            <button
              onClick={() =>
                onAction('Stopping recording', async () => {
                  await api.stopRecording();
                })
              }
              className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded bg-red-600 hover:bg-red-500 text-white text-xs font-medium cursor-pointer"
            >
              <Square className="w-3 h-3 fill-current" />
              Stop
            </button>
          </div>
        ) : (
          <div className="flex items-center gap-2 text-xs text-[var(--text-secondary)]">
            {busyLabel ? (
              <span className="px-2.5 py-1 rounded bg-[var(--accent-soft)] text-[var(--accent)] font-medium">
                {busyLabel}...
              </span>
            ) : (
              <span className="font-mono-num px-2.5 py-1 rounded bg-[var(--bg-elevated)] border border-[var(--border-subtle)]">
                Format: {settings.image_format.toUpperCase()} · Counter #{settings.auto_increment_counter}
              </span>
            )}
          </div>
        )}
      </div>

      {/* Primary Capture Grid */}
      <section className="space-y-2.5">
        <div className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
          Capture & Recording Modes
        </div>
        <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
          <ActionCard
            primary
            icon={<Crop className="w-5 h-5" />}
            title="Region"
            subtitle="Freeze screen & snap windows"
            shortcut={shortcutFor('capture_region')}
            onClick={() =>
              onAction('Opening region selector', () => api.startRegionOverlay('capture_region'))
            }
          />
          <ActionCard
            icon={<Monitor className="w-5 h-5" />}
            title="Fullscreen"
            subtitle="All connected displays"
            shortcut={shortcutFor('capture_fullscreen')}
            onClick={() =>
              onAction('Capturing fullscreen', async () => {
                await api.captureFullscreen(true);
              })
            }
          />
          <ActionCard
            icon={<AppWindow className="w-5 h-5" />}
            title="Active Window"
            subtitle="DWM extended frame bounds"
            shortcut={shortcutFor('capture_active_window')}
            onClick={() =>
              onAction('Capturing active window', async () => {
                await api.captureActiveWindow(true);
              })
            }
          />
          <ActionCard
            icon={<FileText className="w-5 h-5" />}
            title="Region OCR"
            subtitle="Extract text offline to clipboard"
            shortcut={shortcutFor('capture_ocr')}
            onClick={() =>
              onAction('Opening OCR selector', () => api.startRegionOverlay('capture_ocr'))
            }
          />
          <ActionCard
            icon={<Camera className="w-5 h-5" />}
            title="Active Monitor"
            subtitle="Display under cursor"
            onClick={() =>
              onAction('Capturing active monitor', async () => {
                await api.captureActiveMonitor(true);
              })
            }
          />
          <ActionCard
            icon={<ScrollText className="w-5 h-5" />}
            title="Scrolling Window"
            subtitle="Auto-scroll & stitch tall pages"
            onClick={() =>
              onAction('Scrolling capture', async () => {
                await api.captureScrolling(
                  selectedHwnd === '' ? null : Number(selectedHwnd),
                  'mouse_wheel',
                  16
                );
              })
            }
          />
          <ActionCard
            icon={<Video className="w-5 h-5" />}
            title="Record MP4 Region"
            subtitle={`FFmpeg ${settings.recording_codec} @ ${settings.recording_fps}fps`}
            shortcut={shortcutFor('record_screen')}
            onClick={() =>
              onAction('Selecting recording region', () =>
                api.startRegionOverlay('record_mp4_region')
              )
            }
          />
          <ActionCard
            icon={<Film className="w-5 h-5" />}
            title="Record GIF Region"
            subtitle={`2-pass palettegen @ ${settings.gif_fps}fps`}
            onClick={() =>
              onAction('Selecting GIF region', () => api.startRegionOverlay('record_gif_region'))
            }
          />
        </div>
      </section>

      {/* Post-Capture Workflow Strip */}
      <section className="p-4 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
              Post-Capture Pipeline
            </h2>
            <p className="text-xs text-[var(--text-muted)]">
              Steps executed automatically right after every screenshot completes
            </p>
          </div>
          <span className="text-[11px] font-mono-num text-[var(--text-secondary)]">
            {settings.active_uploader_id ? 'Uploader armed' : 'Local only'}
          </span>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {pipelineFlags.map((flag, i) => {
            const active = settings[flag.key];
            return (
              <React.Fragment key={flag.key}>
                <button
                  onClick={() => toggleSettingFlag(flag.key)}
                  className={`inline-flex items-center gap-2 px-3 py-1.5 rounded-lg border text-xs font-medium transition cursor-pointer ${
                    active
                      ? 'bg-[var(--accent-soft)] border-[var(--accent)] text-[var(--accent)]'
                      : 'bg-[var(--bg-elevated)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:border-[var(--border-strong)]'
                  }`}
                >
                  {flag.icon}
                  <span>{flag.label}</span>
                  {active && <Check className="w-3 h-3" />}
                </button>
                {i < pipelineFlags.length - 1 && (
                  <span className="text-[var(--text-muted)] text-xs select-none">→</span>
                )}
              </React.Fragment>
            );
          })}
        </div>
      </section>

      {/* Target Specific Window Bar */}
      <section className="p-4 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2.5 flex-1 min-w-[260px]">
          <AppWindow className="w-4 h-4 text-[var(--text-secondary)] shrink-0" />
          <select
            aria-label="Target window"
            value={selectedHwnd}
            onChange={(e) => setSelectedHwnd(e.target.value ? Number(e.target.value) : '')}
            className="flex-1 bg-[var(--bg-elevated)] border border-[var(--border-subtle)] rounded-lg px-3 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent)]"
          >
            {windows.length === 0 && <option value="">No visible windows found</option>}
            {windows.map((w) => (
              <option key={w.handle} value={w.handle}>
                [{w.process_name}] {w.title} ({w.bounds.width}×{w.bounds.height})
              </option>
            ))}
          </select>
          <button
            onClick={refreshWindows}
            title="Refresh window list"
            className="p-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] hover:border-[var(--border-strong)] text-[var(--text-secondary)] cursor-pointer"
          >
            <RefreshCw className="w-3.5 h-3.5" />
          </button>
        </div>

        <div className="flex items-center gap-2">
          <button
            disabled={selectedHwnd === ''}
            onClick={() =>
              selectedHwnd !== '' &&
              onAction('Capturing selected window', async () => {
                await api.captureSpecificWindow(Number(selectedHwnd));
              })
            }
            className="px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] hover:border-[var(--accent)] text-xs font-medium disabled:opacity-40 cursor-pointer"
          >
            Capture Window
          </button>
          <button
            disabled={selectedHwnd === ''}
            onClick={() =>
              selectedHwnd !== '' &&
              onAction('Scrolling selected window', async () => {
                await api.captureScrolling(Number(selectedHwnd), 'mouse_wheel', 16);
              })
            }
            className="px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] hover:border-[var(--accent)] text-xs font-medium disabled:opacity-40 cursor-pointer"
          >
            Scroll & Stitch
          </button>
        </div>
      </section>

      {/* Recent Captures Filmstrip */}
      <section className="space-y-3">
        <div className="flex items-center justify-between">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-muted)]">
            Recent Captures
          </h2>
          <button
            onClick={onSelectHistory}
            className="text-xs text-[var(--accent)] hover:underline cursor-pointer"
          >
            View all history →
          </button>
        </div>

        {recent.length === 0 ? (
          <div className="p-8 rounded-xl border border-dashed border-[var(--border-strong)] text-center text-xs text-[var(--text-secondary)]">
            No captures yet. Use <span className="font-semibold text-[var(--text-primary)]">Region</span> or{' '}
            <span className="font-semibold text-[var(--text-primary)]">Fullscreen</span> above to take your first shot.
          </div>
        ) : (
          <div className="grid grid-cols-2 md:grid-cols-3 gap-3">
            {recent.slice(0, 6).map((item) => (
              <div
                key={item.id}
                className="group rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] hover:border-[var(--border-strong)] overflow-hidden transition"
              >
                <div className="h-32 bg-[var(--bg-elevated)] flex items-center justify-center overflow-hidden relative">
                  {thumbs[item.id] ? (
                    <img
                      src={thumbs[item.id]}
                      alt={item.file_name}
                      className="w-full h-full object-cover"
                    />
                  ) : (
                    <span className="text-[11px] font-mono-num uppercase text-[var(--text-muted)]">
                      {item.media_type}
                    </span>
                  )}
                  <div className="absolute inset-0 bg-black/55 opacity-0 group-hover:opacity-100 transition flex items-center justify-center gap-2">
                    {item.media_type === 'image' && item.file_path && (
                      <>
                        <button
                          onClick={() => onOpenInEditor(item)}
                          className="px-2.5 py-1 rounded bg-[#14171c] text-white text-[11px] font-medium border border-white/15 hover:border-[var(--accent)] cursor-pointer"
                        >
                          Annotate
                        </button>
                        <button
                          onClick={() =>
                            onAction('Copying image', () => api.copyHistoryImage(item.file_path))
                          }
                          className="px-2.5 py-1 rounded bg-[#14171c] text-white text-[11px] font-medium border border-white/15 hover:border-[var(--accent)] cursor-pointer"
                        >
                          Copy
                        </button>
                      </>
                    )}
                  </div>
                </div>
                <div className="px-3 py-2 flex items-center justify-between gap-2">
                  <div className="truncate text-xs font-medium">{item.file_name}</div>
                  <span className="text-[11px] font-mono-num text-[var(--text-muted)] shrink-0">
                    {item.width > 0 ? `${item.width}×${item.height}` : item.media_type.toUpperCase()}
                  </span>
                </div>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
};

const ActionCard: React.FC<{
  icon: React.ReactNode;
  title: string;
  subtitle: string;
  shortcut?: string;
  primary?: boolean;
  onClick: () => void;
}> = ({ icon, title, subtitle, shortcut, primary, onClick }) => (
  <button
    onClick={onClick}
    className={`text-left p-3.5 rounded-xl border transition flex flex-col justify-between gap-3 cursor-pointer ${
      primary
        ? 'bg-[var(--accent-soft)] border-[var(--accent)]/60 hover:border-[var(--accent)]'
        : 'bg-[var(--bg-surface)] border-[var(--border-subtle)] hover:border-[var(--border-strong)] hover:bg-[var(--bg-elevated)]'
    }`}
  >
    <div className="flex items-start justify-between gap-2">
      <div
        className={`p-2 rounded-lg ${
          primary ? 'bg-[var(--accent)] text-white' : 'bg-[var(--bg-elevated)] text-[var(--text-primary)]'
        }`}
      >
        {icon}
      </div>
      {shortcut && (
        <span className="px-1.5 py-0.5 rounded bg-[var(--bg-canvas)] border border-[var(--border-subtle)] text-[10px] font-mono-num text-[var(--text-secondary)]">
          {shortcut}
        </span>
      )}
    </div>
    <div>
      <div className="text-sm font-semibold">{title}</div>
      <div className="text-[11px] text-[var(--text-secondary)] truncate">{subtitle}</div>
    </div>
  </button>
);
