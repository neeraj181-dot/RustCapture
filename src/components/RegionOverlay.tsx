import React, { useEffect, useMemo, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { api } from '../api';
import type { OverlaySnapshotDto, Rect, WindowInfo } from '../types';

export const RegionOverlay: React.FC = () => {
  const [snapshot, setSnapshot] = useState<OverlaySnapshotDto | null>(null);
  const [cursor, setCursor] = useState<{ x: number; y: number } | null>(null);
  const [dragStart, setDragStart] = useState<{ x: number; y: number } | null>(null);
  const [dragCurrent, setDragCurrent] = useState<{ x: number; y: number } | null>(null);
  const containerRef = useRef<HTMLDivElement>(null);

  const loadSnapshot = async () => {
    try {
      const snap = await api.getOverlaySnapshot();
      setSnapshot(snap);
      setDragStart(null);
      setDragCurrent(null);
    } catch {
      // Snapshot might not be ready on initial mount
    }
  };

  useEffect(() => {
    loadSnapshot();
    const unlisten = listen('overlay-refresh', () => {
      loadSnapshot();
    });
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        api.cancelRegionOverlay();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => {
      unlisten.then((fn) => fn());
      window.removeEventListener('keydown', onKeyDown);
    };
  }, []);

  const toPhysical = (clientX: number, clientY: number): { x: number; y: number } => {
    const el = containerRef.current;
    if (!el || !snapshot) return { x: clientX, y: clientY };
    const r = el.getBoundingClientRect();
    const nx = Math.max(0, Math.min(1, (clientX - r.left) / Math.max(1, r.width)));
    const ny = Math.max(0, Math.min(1, (clientY - r.top) / Math.max(1, r.height)));
    return {
      x: Math.round(nx * snapshot.bounds.width),
      y: Math.round(ny * snapshot.bounds.height),
    };
  };

  const hoveredWindow: WindowInfo | null = useMemo(() => {
    if (!snapshot || !cursor || dragStart) return null;
    const screenX = snapshot.bounds.x + cursor.x;
    const screenY = snapshot.bounds.y + cursor.y;
    const candidates = snapshot.windows.filter((w) => {
      const b = w.bounds;
      return (
        !w.is_minimized &&
        w.title !== 'RustCapture Region Selector' &&
        screenX >= b.x &&
        screenX <= b.x + b.width &&
        screenY >= b.y &&
        screenY <= b.y + b.height
      );
    });
    if (candidates.length === 0) return null;
    candidates.sort(
      (a, b) => a.bounds.width * a.bounds.height - b.bounds.width * b.bounds.height
    );
    return candidates[0];
  }, [snapshot, cursor, dragStart]);

  const activeRect: Rect | null = useMemo(() => {
    if (!snapshot) return null;
    if (dragStart && dragCurrent) {
      const x = Math.min(dragStart.x, dragCurrent.x);
      const y = Math.min(dragStart.y, dragCurrent.y);
      const width = Math.abs(dragCurrent.x - dragStart.x);
      const height = Math.abs(dragCurrent.y - dragStart.y);
      return { x, y, width, height };
    }
    if (hoveredWindow) {
      const x = Math.max(0, hoveredWindow.bounds.x - snapshot.bounds.x);
      const y = Math.max(0, hoveredWindow.bounds.y - snapshot.bounds.y);
      const maxW = Math.max(1, snapshot.bounds.width - x);
      const maxH = Math.max(1, snapshot.bounds.height - y);
      return {
        x,
        y,
        width: Math.min(hoveredWindow.bounds.width, maxW),
        height: Math.min(hoveredWindow.bounds.height, maxH),
      };
    }
    return null;
  }, [snapshot, dragStart, dragCurrent, hoveredWindow]);

  const handleMouseDown = (e: React.MouseEvent) => {
    if (e.button === 2) {
      api.cancelRegionOverlay();
      return;
    }
    if (e.button !== 0) return;
    const pt = toPhysical(e.clientX, e.clientY);
    setDragStart(pt);
    setDragCurrent(pt);
  };

  const handleMouseMove = (e: React.MouseEvent) => {
    const pt = toPhysical(e.clientX, e.clientY);
    setCursor(pt);
    if (dragStart) {
      setDragCurrent(pt);
    }
  };

  const handleMouseUp = async (e: React.MouseEvent) => {
    if (e.button !== 0 || !snapshot) return;
    const pt = toPhysical(e.clientX, e.clientY);
    if (dragStart) {
      const x = Math.min(dragStart.x, pt.x);
      const y = Math.min(dragStart.y, pt.y);
      const w = Math.abs(pt.x - dragStart.x);
      const h = Math.abs(pt.y - dragStart.y);
      setDragStart(null);
      setDragCurrent(null);

      if (w >= 6 && h >= 6) {
        await api.completeRegionOverlay(x, y, w, h);
        return;
      }
      if (hoveredWindow && activeRect && activeRect.width >= 6 && activeRect.height >= 6) {
        await api.completeRegionOverlay(
          activeRect.x,
          activeRect.y,
          activeRect.width,
          activeRect.height
        );
        return;
      }
    }
  };

  if (!snapshot) {
    return (
      <div className="w-screen h-screen bg-black/40 flex items-center justify-center text-white text-sm">
        Preparing region capture...
      </div>
    );
  }

  const pct = (val: number, total: number) => `${(val / Math.max(1, total)) * 100}%`;
  const purposeLabel =
    snapshot.purpose === 'capture_ocr'
      ? 'OCR Region'
      : snapshot.purpose === 'record_mp4_region'
      ? 'Record MP4 Region'
      : snapshot.purpose === 'record_gif_region'
      ? 'Record GIF Region'
      : 'Capture Region';

  return (
    <div
      ref={containerRef}
      onMouseDown={handleMouseDown}
      onMouseMove={handleMouseMove}
      onMouseUp={handleMouseUp}
      onContextMenu={(e) => {
        e.preventDefault();
        api.cancelRegionOverlay();
      }}
      className="relative w-screen h-screen overflow-hidden select-none cursor-crosshair bg-black"
    >
      <img
        src={snapshot.image_data_url}
        alt=""
        draggable={false}
        className="w-full h-full object-fill pointer-events-none"
      />

      {/* Dim backdrop when no active selection */}
      {!activeRect && <div className="absolute inset-0 bg-black/35 pointer-events-none" />}

      {/* 4-strip dim scrim around active selection */}
      {activeRect && (
        <>
          <div
            className="absolute left-0 top-0 right-0 bg-black/45 pointer-events-none"
            style={{ height: pct(activeRect.y, snapshot.bounds.height) }}
          />
          <div
            className="absolute left-0 right-0 bottom-0 bg-black/45 pointer-events-none"
            style={{
              top: pct(activeRect.y + activeRect.height, snapshot.bounds.height),
            }}
          />
          <div
            className="absolute left-0 bg-black/45 pointer-events-none"
            style={{
              top: pct(activeRect.y, snapshot.bounds.height),
              height: pct(activeRect.height, snapshot.bounds.height),
              width: pct(activeRect.x, snapshot.bounds.width),
            }}
          />
          <div
            className="absolute right-0 bg-black/45 pointer-events-none"
            style={{
              top: pct(activeRect.y, snapshot.bounds.height),
              height: pct(activeRect.height, snapshot.bounds.height),
              left: pct(activeRect.x + activeRect.width, snapshot.bounds.width),
            }}
          />
          <div
            className="absolute border-2 border-[#e86a33] shadow-[0_0_0_1px_rgba(0,0,0,0.65)] pointer-events-none"
            style={{
              left: pct(activeRect.x, snapshot.bounds.width),
              top: pct(activeRect.y, snapshot.bounds.height),
              width: pct(activeRect.width, snapshot.bounds.width),
              height: pct(activeRect.height, snapshot.bounds.height),
            }}
          />
        </>
      )}

      {/* Crosshair guides */}
      {cursor && !dragStart && (
        <>
          <div
            className="absolute top-0 bottom-0 w-px bg-white/30 pointer-events-none"
            style={{ left: pct(cursor.x, snapshot.bounds.width) }}
          />
          <div
            className="absolute left-0 right-0 h-px bg-white/30 pointer-events-none"
            style={{ top: pct(cursor.y, snapshot.bounds.height) }}
          />
        </>
      )}

      {/* Top HUD */}
      <div className="absolute top-4 left-1/2 -translate-x-1/2 flex items-center gap-3 px-3.5 py-1.5 rounded-full bg-[#14171c]/90 border border-[#353c4a] text-[#edf0f5] text-xs shadow-lg pointer-events-none">
        <span className="inline-block w-2 h-2 rounded-full bg-[#e86a33]" />
        <span className="font-medium">{purposeLabel}</span>
        <span className="text-[#9099a8]">
          Drag to select or click highlighted window · Esc / Right-click to cancel
        </span>
      </div>

      {/* Live coordinate readout */}
      {cursor && (
        <div
          className="absolute px-2.5 py-1 rounded bg-[#0d0f12]/90 border border-[#353c4a] text-[#edf0f5] text-[11px] font-mono-num shadow-md pointer-events-none"
          style={{
            left: `min(calc(100vw - 190px), calc(${pct(cursor.x, snapshot.bounds.width)} + 14px))`,
            top: `min(calc(100vh - 40px), calc(${pct(cursor.y, snapshot.bounds.height)} + 14px))`,
          }}
        >
          {activeRect
            ? `${activeRect.width} × ${activeRect.height} · (${activeRect.x}, ${activeRect.y})`
            : `(${cursor.x}, ${cursor.y})`}
        </div>
      )}
    </div>
  );
};
