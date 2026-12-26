export type ThemeMode = 'system' | 'dark' | 'light';
export type OutputImageFormat = 'png' | 'jpeg' | 'webp' | 'bmp';
export type CaptureMode = 'fullscreen' | 'active_monitor' | 'region' | 'active_window' | 'scrolling';
export type AfterCaptureStep = 'annotate' | 'copy_to_clipboard' | 'save_to_file' | 'run_ocr' | 'upload';
export type OverlayPurpose = 'capture_region' | 'capture_ocr' | 'record_mp4_region' | 'record_gif_region';
export type RecordingFormat = 'mp4' | 'webm' | 'gif';
export type ScrollMethod = 'mouse_wheel' | 'down_arrow' | 'page_down' | 'scroll_message';

export type HotkeyAction =
  | 'capture_region'
  | 'capture_fullscreen'
  | 'capture_active_window'
  | 'capture_scrolling'
  | 'capture_ocr'
  | 'record_screen'
  | 'record_gif'
  | 'open_main_window';

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface WindowInfo {
  handle: number;
  title: string;
  class_name: string;
  process_name: string;
  bounds: Rect;
  client_bounds: Rect;
  is_minimized: boolean;
}

export interface HotkeyBinding {
  id: string;
  label: string;
  action: HotkeyAction;
  accelerator: string;
  enabled: boolean;
}

export interface WorkflowConfig {
  id: string;
  name: string;
  capture_mode: CaptureMode;
  steps: AfterCaptureStep[];
  uploader_id: string | null;
  auto_copy_url: boolean;
}

export interface AppSettings {
  theme: ThemeMode;
  screenshots_dir: string;
  recordings_dir: string;
  file_name_pattern: string;
  subfolder_pattern: string;
  image_format: OutputImageFormat;
  jpeg_quality: number;
  include_cursor: boolean;
  auto_copy_to_clipboard: boolean;
  auto_save_to_file: boolean;
  open_editor_after_capture: boolean;
  auto_run_ocr_on_capture: boolean;
  auto_upload_after_capture: boolean;
  active_uploader_id: string | null;
  auto_copy_upload_url: boolean;
  minimize_to_tray: boolean;
  start_with_windows: boolean;
  show_notifications: boolean;
  auto_increment_counter: number;
  recording_fps: number;
  gif_fps: number;
  recording_codec: string;
  recording_audio_device: string | null;
  recording_system_audio: boolean;
  ffmpeg_path: string | null;
  ocr_language: string | null;
  hotkeys: HotkeyBinding[];
  workflows: WorkflowConfig[];
  active_workflow_id: string;
}

export interface HistoryItem {
  id: number;
  file_name: string;
  file_path: string;
  created_at: string;
  media_type: string;
  capture_mode: string;
  width: number;
  height: number;
  file_size_bytes: number;
  window_title: string | null;
  process_name: string | null;
  ocr_text: string | null;
  host: string | null;
  url: string | null;
  thumbnail_url: string | null;
  deletion_url: string | null;
  favorite: boolean;
  tags: string[];
}

export interface WorkflowOutcome {
  history_item: HistoryItem;
  copied_image: boolean;
  ocr_text: string | null;
  upload_url: string | null;
  open_in_editor: boolean;
  warnings: string[];
}

export interface OverlaySnapshotDto {
  bounds: Rect;
  image_data_url: string;
  windows: WindowInfo[];
  purpose: OverlayPurpose;
}

export interface OcrLine {
  text: string;
  bounds: Rect | null;
}

export interface OcrResult {
  text: string;
  language: string;
  lines: OcrLine[];
}

export type UploaderKind = 'imgur' | 'git_hub_gist' | 'pastebin' | 's3' | 'custom_sxcu';

export interface UploaderProfile {
  id: string;
  name: string;
  kind: UploaderKind;
  imgur: { client_id: string; access_token: string | null } | null;
  gist: { token: string; public: boolean; description: string } | null;
  pastebin: { api_dev_key: string; api_user_key: string | null; visibility: string; expiration: string } | null;
  s3: {
    endpoint: string;
    region: string;
    bucket: string;
    access_key_id: string;
    secret_access_key: string;
    key_prefix: string;
    public_base_url: string | null;
  } | null;
  sxcu: Record<string, unknown> | null;
}

export interface UploadOutput {
  host: string;
  url: string;
  thumbnail_url: string | null;
  deletion_url: string | null;
}

export interface FfmpegStatusDto {
  available: boolean;
  path: string | null;
}

export interface AudioDevice {
  name: string;
  kind: string;
}

export interface RecordingStatus {
  is_recording: boolean;
  elapsed_ms: number;
  format: RecordingFormat | null;
  output_path: string | null;
}

export interface RuntimeMetricsDto {
  working_set_mb: number;
  private_bytes_mb: number;
  uptime_secs: number;
  config_dir: string;
  data_dir: string;
  history_db_bytes: number;
}
