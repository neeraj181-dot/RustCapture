import { invoke } from '@tauri-apps/api/core';
import type {
  AfterCaptureStep,
  AppSettings,
  AudioDevice,
  FfmpegStatusDto,
  HistoryItem,
  OcrResult,
  OverlayPurpose,
  OverlaySnapshotDto,
  RecordingFormat,
  RecordingStatus,
  Rect,
  RuntimeMetricsDto,
  ScrollMethod,
  UploadOutput,
  UploaderProfile,
  WindowInfo,
  WorkflowOutcome,
} from './types';

export const api = {
  getSettings: () => invoke<AppSettings>('get_settings'),
  saveSettings: (settings: AppSettings) => invoke<AppSettings>('save_settings', { settings }),
  previewNamePattern: (pattern: string) => invoke<string>('preview_name_pattern', { pattern }),

  getHistory: (search?: string, limit = 120, offset = 0) =>
    invoke<HistoryItem[]>('get_history', { search: search || null, limit, offset }),
  toggleHistoryFavorite: (id: number) => invoke<boolean>('toggle_history_favorite', { id }),
  deleteHistoryItem: (id: number, deleteFile = false) =>
    invoke<void>('delete_history_item', { id, deleteFile }),
  readImageDataUrl: (path: string) => invoke<string>('read_image_data_url', { path }),
  copyHistoryImage: (path: string) => invoke<void>('copy_history_image', { path }),
  copyText: (text: string) => invoke<void>('copy_text', { text }),
  revealInExplorer: (path: string) => invoke<void>('reveal_in_explorer', { path }),

  captureFullscreen: (hideWindow = true, stepsOverride?: AfterCaptureStep[]) =>
    invoke<WorkflowOutcome>('capture_fullscreen', {
      hideWindow,
      stepsOverride: stepsOverride ?? null,
    }),
  captureActiveMonitor: (hideWindow = true, stepsOverride?: AfterCaptureStep[]) =>
    invoke<WorkflowOutcome>('capture_active_monitor', {
      hideWindow,
      stepsOverride: stepsOverride ?? null,
    }),
  captureActiveWindow: (hideWindow = true, stepsOverride?: AfterCaptureStep[]) =>
    invoke<WorkflowOutcome>('capture_active_window', {
      hideWindow,
      stepsOverride: stepsOverride ?? null,
    }),
  listOpenWindows: () => invoke<WindowInfo[]>('list_open_windows'),
  captureSpecificWindow: (handle: number) =>
    invoke<WorkflowOutcome>('capture_specific_window', { handle }),
  captureScrolling: (windowHandle?: number | null, scrollMethod?: ScrollMethod, maxFrames = 16) =>
    invoke<WorkflowOutcome>('capture_scrolling', {
      windowHandle: windowHandle ?? null,
      scrollMethod: scrollMethod ?? null,
      maxFrames,
    }),

  startRegionOverlay: (purpose: OverlayPurpose = 'capture_region', stepsOverride?: AfterCaptureStep[]) =>
    invoke<void>('start_region_overlay', { purpose, stepsOverride: stepsOverride ?? null }),
  getOverlaySnapshot: () => invoke<OverlaySnapshotDto>('get_overlay_snapshot'),
  completeRegionOverlay: (x: number, y: number, width: number, height: number) =>
    invoke<WorkflowOutcome | null>('complete_region_overlay', { x, y, width, height }),
  cancelRegionOverlay: () => invoke<void>('cancel_region_overlay'),

  runOcrOnHistory: (historyId: number, filePath: string, language?: string | null) =>
    invoke<OcrResult>('run_ocr_on_history', { historyId, filePath, language: language ?? null }),
  listOcrLanguages: () => invoke<string[]>('list_ocr_languages'),

  saveEditedCanvasPng: (destPath: string, pngDataUrl: string, copyToClipboard: boolean) =>
    invoke<string>('save_edited_canvas_png', { destPath, pngDataUrl, copyToClipboard }),

  listUploaders: () => invoke<UploaderProfile[]>('list_uploaders'),
  saveUploaders: (profiles: UploaderProfile[]) => invoke<void>('save_uploaders', { profiles }),
  importSxcuJson: (rawJson: string) => invoke<UploaderProfile>('import_sxcu_json', { rawJson }),
  uploadHistoryItem: (historyId: number, filePath: string, uploaderId: string) =>
    invoke<UploadOutput>('upload_history_item', { historyId, filePath, uploaderId }),

  findFfmpegStatus: () => invoke<FfmpegStatusDto>('find_ffmpeg_status'),
  listAudioDevices: () => invoke<AudioDevice[]>('list_audio_devices'),
  startRecording: (format: RecordingFormat, region?: Rect | null) =>
    invoke<RecordingStatus>('start_recording', { format, region: region ?? null }),
  stopRecording: () => invoke<HistoryItem>('stop_recording'),
  getRecordingStatus: () => invoke<RecordingStatus>('get_recording_status'),

  reloadShortcuts: () => invoke<void>('reload_shortcuts'),
  getRuntimeMetrics: () => invoke<RuntimeMetricsDto>('get_runtime_metrics'),
};
