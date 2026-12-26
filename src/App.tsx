import React, { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import {
  Aperture,
  History,
  Pencil,
  Settings,
  Workflow,
} from 'lucide-react';
import { api } from './api';
import { AnnotationEditor } from './components/AnnotationEditor';
import { CaptureDashboard } from './components/CaptureDashboard';
import { HistoryView } from './components/HistoryView';
import { RegionOverlay } from './components/RegionOverlay';
import { SettingsView } from './components/SettingsView';
import { WorkflowsUploadersView } from './components/WorkflowsUploadersView';
import type {
  AppSettings,
  HistoryItem,
  RecordingStatus,
  UploaderProfile,
  WorkflowOutcome,
} from './types';

type NavTab = 'capture' | 'history' | 'editor' | 'workflows' | 'settings';

export function App() {
  const isOverlay = new URLSearchParams(window.location.search).get('window') === 'overlay';
  if (isOverlay) {
    return <RegionOverlay />;
  }

  return <MainShell />;
}

const MainShell: React.FC = () => {
  const [tab, setTab] = useState<NavTab>('capture');
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [history, setHistory] = useState<HistoryItem[]>([]);
  const [uploaders, setUploaders] = useState<UploaderProfile[]>([]);
  const [editorItem, setEditorItem] = useState<HistoryItem | null>(null);
  const [recordingStatus, setRecordingStatus] = useState<RecordingStatus>({
    is_recording: false,
    elapsed_ms: 0,
    format: null,
    output_path: null,
  });
  const [busyLabel, setBusyLabel] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  const notify = (msg: string) => {
    setToast(msg);
  };

  useEffect(() => {
    if (!toast) return;
    const t = setTimeout(() => setToast(null), 4000);
    return () => clearTimeout(t);
  }, [toast]);

  const refreshHistory = async (search?: string) => {
    try {
      const list = await api.getHistory(search);
      setHistory(list);
    } catch {
      // Ignore transient errors
    }
  };

  const reloadUploaders = async () => {
    try {
      setUploaders(await api.listUploaders());
    } catch {
      setUploaders([]);
    }
  };

  useEffect(() => {
    api.getSettings().then(setSettings);
    refreshHistory();
    reloadUploaders();
    api.getRecordingStatus().then(setRecordingStatus);
  }, []);

  // Apply light/dark theme class
  useEffect(() => {
    if (!settings) return;
    const root = document.documentElement;
    if (settings.theme === 'light') {
      root.classList.remove('dark');
      root.classList.add('light');
    } else {
      root.classList.remove('light');
      root.classList.add('dark');
    }
  }, [settings?.theme]);

  // Recording timer polling while active
  useEffect(() => {
    if (!recordingStatus.is_recording) return;
    const id = setInterval(() => {
      api.getRecordingStatus().then(setRecordingStatus);
    }, 500);
    return () => clearInterval(id);
  }, [recordingStatus.is_recording]);

  // Listen to backend capture, tray, and hotkey events
  useEffect(() => {
    const u1 = listen<WorkflowOutcome>('capture-completed', ({ payload }) => {
      refreshHistory();
      if (payload.open_in_editor && payload.history_item.file_path) {
        setEditorItem(payload.history_item);
        setTab('editor');
      }
      if (payload.ocr_text) {
        notify(`OCR extracted (${payload.ocr_text.length} chars)`);
      } else if (payload.upload_url) {
        notify(`Uploaded: ${payload.upload_url}`);
      } else if (payload.copied_image) {
        notify(`Captured ${payload.history_item.width}×${payload.history_item.height} & copied`);
      }
    });

    const u2 = listen<RecordingStatus>('recording-status', ({ payload }) => {
      setRecordingStatus(payload);
    });

    const u3 = listen<HistoryItem>('recording-completed', ({ payload }) => {
      refreshHistory();
      notify(`Saved recording: ${payload.file_name}`);
    });

    const u4 = listen<string>('tray-action', async ({ payload }) => {
      if (payload === 'capture_region') await api.startRegionOverlay('capture_region');
      else if (payload === 'capture_fullscreen') await api.captureFullscreen(true);
      else if (payload === 'capture_active_window') await api.captureActiveWindow(true);
      else if (payload === 'capture_ocr') await api.startRegionOverlay('capture_ocr');
      else if (payload === 'capture_scrolling') await api.captureScrolling(null, 'mouse_wheel', 16);
      else if (payload === 'toggle_record_mp4') {
        const st = await api.getRecordingStatus();
        if (st.is_recording) await api.stopRecording();
        else await api.startRecording('mp4');
      } else if (payload === 'toggle_record_gif') {
        const st = await api.getRecordingStatus();
        if (st.is_recording) await api.stopRecording();
        else await api.startRecording('gif');
      }
    });

    return () => {
      u1.then((f) => f());
      u2.then((f) => f());
      u3.then((f) => f());
      u4.then((f) => f());
    };
  }, []);

  const handleSaveSettings = async (next: AppSettings) => {
    const saved = await api.saveSettings(next);
    setSettings(saved);
  };

  const runAction = async (label: string, fn: () => Promise<void>) => {
    setBusyLabel(label);
    try {
      await fn();
    } catch (e) {
      notify(`${label} failed: ${String(e)}`);
    } finally {
      setBusyLabel(null);
    }
  };

  if (!settings) {
    return (
      <div className="h-screen w-screen flex items-center justify-center text-xs text-[var(--text-secondary)]">
        Starting RustCapture...
      </div>
    );
  }

  const navItems: Array<{ id: NavTab; label: string; icon: React.ReactNode }> = [
    { id: 'capture', label: 'Capture', icon: <Aperture className="w-4 h-4" /> },
    { id: 'history', label: 'History', icon: <History className="w-4 h-4" /> },
    { id: 'editor', label: 'Editor', icon: <Pencil className="w-4 h-4" /> },
    { id: 'workflows', label: 'Workflows', icon: <Workflow className="w-4 h-4" /> },
    { id: 'settings', label: 'Settings', icon: <Settings className="w-4 h-4" /> },
  ];

  return (
    <div className="h-screen w-screen flex bg-[var(--bg-canvas)] text-[var(--text-primary)] overflow-hidden">
      {/* Sidebar Rail */}
      <aside className="w-52 border-r border-[var(--border-subtle)] bg-[var(--bg-surface)] flex flex-col justify-between p-3 shrink-0">
        <div className="space-y-5">
          <div className="px-2 pt-1 flex items-center gap-2.5">
            <div className="w-7 h-7 rounded-lg bg-[#14171c] border border-[var(--border-strong)] flex items-center justify-center">
              <Aperture className="w-4 h-4 text-[var(--accent)]" />
            </div>
            <div>
              <div className="text-sm font-semibold tracking-tight leading-none">RustCapture</div>
              <div className="text-[10px] text-[var(--text-muted)] font-mono-num mt-0.5">v0.1.0 · Native</div>
            </div>
          </div>

          <nav className="space-y-1">
            {navItems.map((n) => {
              const active = tab === n.id;
              return (
                <button
                  key={n.id}
                  onClick={() => setTab(n.id)}
                  className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-lg text-xs font-medium transition cursor-pointer ${
                    active
                      ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                      : 'text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)] hover:text-[var(--text-primary)]'
                  }`}
                >
                  {n.icon}
                  <span>{n.label}</span>
                </button>
              );
            })}
          </nav>
        </div>

        <div className="px-2 py-2 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-[11px] space-y-1">
          <div className="flex items-center justify-between text-[var(--text-secondary)]">
            <span>Captures</span>
            <span className="font-mono-num font-semibold text-[var(--text-primary)]">{history.length}</span>
          </div>
          <div className="flex items-center justify-between text-[var(--text-secondary)]">
            <span>Uploaders</span>
            <span className="font-mono-num font-semibold text-[var(--text-primary)]">{uploaders.length}</span>
          </div>
        </div>
      </aside>

      {/* Active View */}
      <main className="flex-1 min-w-0 h-full overflow-hidden relative">
        {tab === 'capture' && (
          <CaptureDashboard
            settings={settings}
            recent={history}
            recordingStatus={recordingStatus}
            busyLabel={busyLabel}
            onUpdateSettings={handleSaveSettings}
            onOpenInEditor={(item) => {
              setEditorItem(item);
              setTab('editor');
            }}
            onSelectHistory={() => setTab('history')}
            onAction={runAction}
          />
        )}

        {tab === 'history' && (
          <HistoryView
            items={history}
            uploaders={uploaders}
            onRefresh={refreshHistory}
            onOpenInEditor={(item) => {
              setEditorItem(item);
              setTab('editor');
            }}
            onNotify={notify}
          />
        )}

        {tab === 'editor' && (
          <AnnotationEditor
            item={editorItem}
            onSaved={() => refreshHistory()}
            onNotify={notify}
          />
        )}

        {tab === 'workflows' && (
          <WorkflowsUploadersView
            settings={settings}
            uploaders={uploaders}
            onSaveSettings={handleSaveSettings}
            onReloadUploaders={reloadUploaders}
            onNotify={notify}
          />
        )}

        {tab === 'settings' && (
          <SettingsView
            settings={settings}
            onSaveSettings={handleSaveSettings}
            onNotify={notify}
          />
        )}

        {/* Toast Notification */}
        {toast && (
          <div className="fixed bottom-4 left-1/2 -translate-x-1/2 px-4 py-2 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-strong)] text-xs font-medium shadow-xl z-50">
            {toast}
          </div>
        )}
      </main>
    </div>
  );
};

export default App;
