import React, { useState } from 'react';
import { Check, FileCode2, Plus, Trash2, Upload, Workflow } from 'lucide-react';
import { api } from '../api';
import type {
  AfterCaptureStep,
  AppSettings,
  CaptureMode,
  UploaderKind,
  UploaderProfile,
  WorkflowConfig,
} from '../types';

interface Props {
  settings: AppSettings;
  uploaders: UploaderProfile[];
  onSaveSettings: (next: AppSettings) => Promise<void>;
  onReloadUploaders: () => Promise<void>;
  onNotify: (msg: string) => void;
}

const ALL_STEPS: Array<{ id: AfterCaptureStep; label: string }> = [
  { id: 'annotate', label: 'Open in Editor' },
  { id: 'copy_to_clipboard', label: 'Copy Image' },
  { id: 'save_to_file', label: 'Save to File' },
  { id: 'run_ocr', label: 'Run Offline OCR' },
  { id: 'upload', label: 'Upload' },
];

export const WorkflowsUploadersView: React.FC<Props> = ({
  settings,
  uploaders,
  onSaveSettings,
  onReloadUploaders,
  onNotify,
}) => {
  const [newKind, setNewKind] = useState<UploaderKind>('imgur');
  const [name, setName] = useState('');
  const [imgurClientId, setImgurClientId] = useState('');
  const [gistToken, setGistToken] = useState('');
  const [pastebinKey, setPastebinKey] = useState('');
  const [s3Endpoint, setS3Endpoint] = useState('https://s3.us-east-1.amazonaws.com');
  const [s3Region, setS3Region] = useState('us-east-1');
  const [s3Bucket, setS3Bucket] = useState('');
  const [s3AccessKey, setS3AccessKey] = useState('');
  const [s3SecretKey, setS3SecretKey] = useState('');
  const [s3Prefix, setS3Prefix] = useState('captures');
  const [s3PublicUrl, setS3PublicUrl] = useState('');
  const [sxcuText, setSxcuText] = useState('');

  const [wfName, setWfName] = useState('');
  const [wfMode, setWfMode] = useState<CaptureMode>('region');
  const [wfSteps, setWfSteps] = useState<AfterCaptureStep[]>(['copy_to_clipboard', 'save_to_file']);

  const handleAddUploader = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      if (newKind === 'custom_sxcu') {
        await api.importSxcuJson(sxcuText);
        setSxcuText('');
        await onReloadUploaders();
        onNotify('Imported .sxcu custom uploader');
        return;
      }

      const profile: UploaderProfile = {
        id: `${newKind}-${Date.now()}`,
        name: name.trim() || newKind.toUpperCase(),
        kind: newKind,
        imgur: newKind === 'imgur' ? { client_id: imgurClientId.trim(), access_token: null } : null,
        gist:
          newKind === 'git_hub_gist'
            ? { token: gistToken.trim(), public: false, description: 'RustCapture snippet' }
            : null,
        pastebin:
          newKind === 'pastebin'
            ? { api_dev_key: pastebinKey.trim(), api_user_key: null, visibility: '1', expiration: 'N' }
            : null,
        s3:
          newKind === 's3'
            ? {
                endpoint: s3Endpoint.trim(),
                region: s3Region.trim(),
                bucket: s3Bucket.trim(),
                access_key_id: s3AccessKey.trim(),
                secret_access_key: s3SecretKey.trim(),
                key_prefix: s3Prefix.trim(),
                public_base_url: s3PublicUrl.trim() || null,
              }
            : null,
        sxcu: null,
      };

      const updated = [...uploaders, profile];
      await api.saveUploaders(updated);
      await onReloadUploaders();
      setName('');
      onNotify(`Saved uploader "${profile.name}" (credentials DPAPI-encrypted)`);
    } catch (err) {
      onNotify(`Failed to save uploader: ${String(err)}`);
    }
  };

  const handleDeleteUploader = async (id: string) => {
    const updated = uploaders.filter((u) => u.id !== id);
    await api.saveUploaders(updated);
    if (settings.active_uploader_id === id) {
      await onSaveSettings({ ...settings, active_uploader_id: null });
    }
    await onReloadUploaders();
    onNotify('Uploader removed');
  };

  const handleSetActiveUploader = async (id: string) => {
    await onSaveSettings({ ...settings, active_uploader_id: id });
    onNotify('Active uploader updated');
  };

  const handleAddWorkflow = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!wfName.trim() || wfSteps.length === 0) return;
    const nextWf: WorkflowConfig = {
      id: `wf-${Date.now()}`,
      name: wfName.trim(),
      capture_mode: wfMode,
      steps: wfSteps,
      uploader_id: settings.active_uploader_id,
      auto_copy_url: true,
    };
    await onSaveSettings({
      ...settings,
      workflows: [...settings.workflows, nextWf],
    });
    setWfName('');
    onNotify(`Workflow "${nextWf.name}" created`);
  };

  const handleActivateWorkflow = async (wf: WorkflowConfig) => {
    await onSaveSettings({
      ...settings,
      active_workflow_id: wf.id,
      open_editor_after_capture: wf.steps.includes('annotate'),
      auto_copy_to_clipboard: wf.steps.includes('copy_to_clipboard'),
      auto_save_to_file: wf.steps.includes('save_to_file'),
      auto_run_ocr_on_capture: wf.steps.includes('run_ocr'),
      auto_upload_after_capture: wf.steps.includes('upload'),
    });
    onNotify(`Activated workflow "${wf.name}"`);
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-5 space-y-8">
      {/* Post-capture Workflows */}
      <section className="space-y-4">
        <div>
          <h1 className="text-lg font-semibold flex items-center gap-2">
            <Workflow className="w-4 h-4 text-[var(--accent)]" />
            Post-Capture Workflows
          </h1>
          <p className="text-xs text-[var(--text-secondary)]">
            Create reusable capture chains combining annotation, clipboard, disk save, offline OCR, and uploads.
          </p>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
          {settings.workflows.map((wf) => {
            const active = settings.active_workflow_id === wf.id;
            return (
              <div
                key={wf.id}
                className={`p-3.5 rounded-xl border space-y-2.5 ${
                  active
                    ? 'bg-[var(--accent-soft)] border-[var(--accent)]'
                    : 'bg-[var(--bg-surface)] border-[var(--border-subtle)]'
                }`}
              >
                <div className="flex items-center justify-between gap-2">
                  <div className="text-sm font-semibold">{wf.name}</div>
                  {active ? (
                    <span className="inline-flex items-center gap-1 text-[11px] text-[var(--accent)] font-medium">
                      <Check className="w-3.5 h-3.5" /> Active
                    </span>
                  ) : (
                    <button
                      onClick={() => handleActivateWorkflow(wf)}
                      className="text-[11px] px-2 py-0.5 rounded bg-[var(--bg-elevated)] border border-[var(--border-subtle)] hover:border-[var(--accent)] cursor-pointer"
                    >
                      Activate
                    </button>
                  )}
                </div>
                <div className="flex flex-wrap gap-1">
                  {wf.steps.map((s) => (
                    <span
                      key={s}
                      className="px-2 py-0.5 rounded bg-[var(--bg-canvas)] border border-[var(--border-subtle)] text-[10px] font-mono-num"
                    >
                      {s}
                    </span>
                  ))}
                </div>
              </div>
            );
          })}
        </div>

        <form
          onSubmit={handleAddWorkflow}
          className="p-4 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3"
        >
          <div className="text-xs font-semibold">New Workflow Preset</div>
          <div className="flex flex-wrap gap-3">
            <input
              value={wfName}
              onChange={(e) => setWfName(e.target.value)}
              placeholder="Workflow name (e.g. Bug Report)"
              className="flex-1 min-w-[200px] px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs"
            />
            <select
              value={wfMode}
              onChange={(e) => setWfMode(e.target.value as CaptureMode)}
              className="px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs"
            >
              <option value="region">Region</option>
              <option value="fullscreen">Fullscreen</option>
              <option value="active_window">Active Window</option>
              <option value="scrolling">Scrolling</option>
            </select>
          </div>
          <div className="flex flex-wrap gap-2">
            {ALL_STEPS.map((st) => {
              const checked = wfSteps.includes(st.id);
              return (
                <button
                  type="button"
                  key={st.id}
                  onClick={() =>
                    setWfSteps((prev) =>
                      checked ? prev.filter((x) => x !== st.id) : [...prev, st.id]
                    )
                  }
                  className={`px-2.5 py-1 rounded-lg border text-xs cursor-pointer ${
                    checked
                      ? 'bg-[var(--accent-soft)] border-[var(--accent)] text-[var(--accent)]'
                      : 'bg-[var(--bg-elevated)] border-[var(--border-subtle)] text-[var(--text-secondary)]'
                  }`}
                >
                  {st.label}
                </button>
              );
            })}
          </div>
          <button
            type="submit"
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-white text-xs font-medium cursor-pointer"
          >
            <Plus className="w-3.5 h-3.5" />
            Add Workflow
          </button>
        </form>
      </section>

      {/* Uploaders & .sxcu */}
      <section className="space-y-4">
        <div>
          <h2 className="text-lg font-semibold flex items-center gap-2">
            <Upload className="w-4 h-4 text-[var(--accent)]" />
            Upload Providers & ShareX .sxcu
          </h2>
          <p className="text-xs text-[var(--text-secondary)]">
            Credentials are encrypted at rest with Windows DPAPI (`CryptProtectData`). Supports ShareX `.sxcu` JSON uploaders.
          </p>
        </div>

        {uploaders.length > 0 && (
          <div className="space-y-2">
            {uploaders.map((u) => {
              const isDefault = settings.active_uploader_id === u.id;
              return (
                <div
                  key={u.id}
                  className="p-3 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] flex items-center justify-between gap-3"
                >
                  <div>
                    <div className="text-xs font-semibold flex items-center gap-2">
                      {u.name}
                      <span className="px-1.5 py-0.5 rounded bg-[var(--bg-elevated)] text-[10px] font-mono-num text-[var(--text-secondary)]">
                        {u.kind}
                      </span>
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      onClick={() => handleSetActiveUploader(u.id)}
                      className={`px-2.5 py-1 rounded-lg text-xs cursor-pointer ${
                        isDefault
                          ? 'bg-[var(--accent)] text-white font-medium'
                          : 'bg-[var(--bg-elevated)] border border-[var(--border-subtle)]'
                      }`}
                    >
                      {isDefault ? 'Default' : 'Set Default'}
                    </button>
                    <button
                      onClick={() => handleDeleteUploader(u.id)}
                      className="p-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-red-400 hover:border-red-500/50 cursor-pointer"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}

        <form
          onSubmit={handleAddUploader}
          className="p-4 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3"
        >
          <div className="flex items-center justify-between gap-3">
            <div className="text-xs font-semibold">Add Uploader / Import .sxcu</div>
            <select
              value={newKind}
              onChange={(e) => setNewKind(e.target.value as UploaderKind)}
              className="px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs"
            >
              <option value="imgur">Imgur</option>
              <option value="s3">S3-Compatible (AWS / R2 / MinIO)</option>
              <option value="git_hub_gist">GitHub Gist (Text)</option>
              <option value="pastebin">Pastebin (Text)</option>
              <option value="custom_sxcu">Custom ShareX (.sxcu JSON)</option>
            </select>
          </div>

          {newKind !== 'custom_sxcu' && (
            <input
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Profile display name"
              className="w-full px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs"
            />
          )}

          {newKind === 'imgur' && (
            <input
              value={imgurClientId}
              onChange={(e) => setImgurClientId(e.target.value)}
              placeholder="Imgur Client-ID"
              className="w-full px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs font-mono-num"
            />
          )}

          {newKind === 'git_hub_gist' && (
            <input
              type="password"
              value={gistToken}
              onChange={(e) => setGistToken(e.target.value)}
              placeholder="GitHub Personal Access Token (gist scope)"
              className="w-full px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs font-mono-num"
            />
          )}

          {newKind === 'pastebin' && (
            <input
              type="password"
              value={pastebinKey}
              onChange={(e) => setPastebinKey(e.target.value)}
              placeholder="Pastebin API Dev Key"
              className="w-full px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs font-mono-num"
            />
          )}

          {newKind === 's3' && (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
              <input
                value={s3Endpoint}
                onChange={(e) => setS3Endpoint(e.target.value)}
                placeholder="Endpoint (https://...)"
                className="px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs"
              />
              <input
                value={s3Region}
                onChange={(e) => setS3Region(e.target.value)}
                placeholder="Region (e.g. us-east-1 or auto)"
                className="px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs"
              />
              <input
                value={s3Bucket}
                onChange={(e) => setS3Bucket(e.target.value)}
                placeholder="Bucket name"
                className="px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs"
              />
              <input
                value={s3Prefix}
                onChange={(e) => setS3Prefix(e.target.value)}
                placeholder="Key prefix (e.g. captures)"
                className="px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs"
              />
              <input
                value={s3AccessKey}
                onChange={(e) => setS3AccessKey(e.target.value)}
                placeholder="Access Key ID"
                className="px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs font-mono-num"
              />
              <input
                type="password"
                value={s3SecretKey}
                onChange={(e) => setS3SecretKey(e.target.value)}
                placeholder="Secret Access Key"
                className="px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs font-mono-num"
              />
              <input
                value={s3PublicUrl}
                onChange={(e) => setS3PublicUrl(e.target.value)}
                placeholder="Optional Public CDN Base URL (https://cdn.example.com)"
                className="md:col-span-2 px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs"
              />
            </div>
          )}

          {newKind === 'custom_sxcu' && (
            <textarea
              rows={6}
              value={sxcuText}
              onChange={(e) => setSxcuText(e.target.value)}
              placeholder='Paste ShareX .sxcu JSON here (e.g. {"Version":"15.0","Name":"MyHost","RequestURL":"https://...","Body":"MultipartFormData","FileFormName":"file","URL":"{json:url}"})'
              className="w-full px-3 py-2 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs font-mono-num"
            />
          )}

          <button
            type="submit"
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-white text-xs font-medium cursor-pointer"
          >
            <FileCode2 className="w-3.5 h-3.5" />
            {newKind === 'custom_sxcu' ? 'Import .sxcu' : 'Save Uploader'}
          </button>
        </form>
      </section>
    </div>
  );
};
