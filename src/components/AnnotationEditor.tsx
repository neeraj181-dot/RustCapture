import React, { useEffect, useRef, useState } from 'react';
import {
  ArrowUpRight,
  Check,
  Circle,
  Clipboard,
  Crop,
  Droplets,
  Grid3x3,
  Highlighter,
  Maximize2,
  Minus,
  MousePointer,
  Pen,
  Redo2,
  Save,
  Square,
  Trash2,
  Type,
  Undo2,
} from 'lucide-react';
import { api } from '../api';
import type { HistoryItem } from '../types';

type Tool =
  | 'select'
  | 'arrow'
  | 'rect'
  | 'ellipse'
  | 'line'
  | 'freehand'
  | 'text'
  | 'step'
  | 'highlight'
  | 'blur'
  | 'pixelate'
  | 'crop';

interface Shape {
  id: string;
  tool: Exclude<Tool, 'select' | 'crop'>;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  color: string;
  strokeWidth: number;
  points?: Array<{ x: number; y: number }>;
  text?: string;
  stepNumber?: number;
  intensity?: number;
}

interface Props {
  item: HistoryItem | null;
  onSaved: () => void;
  onNotify: (msg: string) => void;
}

const SWATCHES = ['#e86a33', '#ef4444', '#f59e0b', '#22c55e', '#3b82f6', '#ffffff', '#111827'];

export const AnnotationEditor: React.FC<Props> = ({ item, onSaved, onNotify }) => {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const baseImageRef = useRef<HTMLImageElement | null>(null);
  const [imgSize, setImgSize] = useState<{ w: number; h: number }>({ w: 0, h: 0 });
  const [tool, setTool] = useState<Tool>('arrow');
  const [color, setColor] = useState('#e86a33');
  const [strokeWidth, setStrokeWidth] = useState(4);
  const [blurRadius, setBlurRadius] = useState(12);
  const [shapes, setShapes] = useState<Shape[]>([]);
  const [redoStack, setRedoStack] = useState<Shape[][]>([]);
  const [undoStack, setUndoStack] = useState<Shape[][]>([]);
  const [draft, setDraft] = useState<Shape | null>(null);
  const [cropRect, setCropRect] = useState<{ x: number; y: number; w: number; h: number } | null>(null);
  const [cropDragStart, setCropDragStart] = useState<{ x: number; y: number } | null>(null);
  const [textDraft, setTextDraft] = useState<{ x: number; y: number; value: string } | null>(null);
  const [stepCounter, setStepCounter] = useState(1);
  const [resizeOpen, setResizeOpen] = useState(false);
  const [resizeW, setResizeW] = useState(0);
  const [resizeH, setResizeH] = useState(0);
  const [keepAspect, setKeepAspect] = useState(true);
  const [zoom, setZoom] = useState(1);

  useEffect(() => {
    if (!item?.file_path) return;
    let cancelled = false;
    api.readImageDataUrl(item.file_path).then((url) => {
      if (cancelled) return;
      const img = new Image();
      img.onload = () => {
        if (cancelled) return;
        baseImageRef.current = img;
        setImgSize({ w: img.naturalWidth, h: img.naturalHeight });
        setResizeW(img.naturalWidth);
        setResizeH(img.naturalHeight);
        setShapes([]);
        setUndoStack([]);
        setRedoStack([]);
        setCropRect(null);
        setStepCounter(1);
      };
      img.src = url;
    });
    return () => {
      cancelled = true;
    };
  }, [item?.id, item?.file_path]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
        e.preventDefault();
        handleUndo();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'y') {
        e.preventDefault();
        handleRedo();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [shapes, undoStack, redoStack]);

  useEffect(() => {
    drawCanvas();
  }, [imgSize, shapes, draft, cropRect]);

  const drawCanvas = () => {
    const canvas = canvasRef.current;
    const baseImg = baseImageRef.current;
    if (!canvas || !baseImg || imgSize.w === 0) return;

    canvas.width = imgSize.w;
    canvas.height = imgSize.h;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    ctx.clearRect(0, 0, imgSize.w, imgSize.h);
    ctx.drawImage(baseImg, 0, 0, imgSize.w, imgSize.h);

    const allShapes = draft ? [...shapes, draft] : shapes;
    for (const s of allShapes) {
      renderShape(ctx, s, canvas);
    }

    if (cropRect && cropRect.w > 2 && cropRect.h > 2) {
      ctx.save();
      ctx.fillStyle = 'rgba(0,0,0,0.5)';
      ctx.fillRect(0, 0, imgSize.w, cropRect.y);
      ctx.fillRect(0, cropRect.y + cropRect.h, imgSize.w, imgSize.h - (cropRect.y + cropRect.h));
      ctx.fillRect(0, cropRect.y, cropRect.x, cropRect.h);
      ctx.fillRect(cropRect.x + cropRect.w, cropRect.y, imgSize.w - (cropRect.x + cropRect.w), cropRect.h);
      ctx.strokeStyle = '#e86a33';
      ctx.lineWidth = 2;
      ctx.setLineDash([6, 4]);
      ctx.strokeRect(cropRect.x, cropRect.y, cropRect.w, cropRect.h);
      ctx.restore();
    }
  };

  const renderShape = (ctx: CanvasRenderingContext2D, s: Shape, canvas: HTMLCanvasElement) => {
    const rx = Math.min(s.x1, s.x2);
    const ry = Math.min(s.y1, s.y2);
    const rw = Math.abs(s.x2 - s.x1);
    const rh = Math.abs(s.y2 - s.y1);

    ctx.save();
    ctx.strokeStyle = s.color;
    ctx.fillStyle = s.color;
    ctx.lineWidth = s.strokeWidth;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';

    switch (s.tool) {
      case 'rect':
        ctx.strokeRect(rx, ry, rw, rh);
        break;
      case 'ellipse':
        ctx.beginPath();
        ctx.ellipse(rx + rw / 2, ry + rh / 2, Math.max(1, rw / 2), Math.max(1, rh / 2), 0, 0, Math.PI * 2);
        ctx.stroke();
        break;
      case 'line':
        ctx.beginPath();
        ctx.moveTo(s.x1, s.y1);
        ctx.lineTo(s.x2, s.y2);
        ctx.stroke();
        break;
      case 'arrow': {
        ctx.beginPath();
        ctx.moveTo(s.x1, s.y1);
        ctx.lineTo(s.x2, s.y2);
        ctx.stroke();
        const angle = Math.atan2(s.y2 - s.y1, s.x2 - s.x1);
        const head = Math.max(12, s.strokeWidth * 4);
        ctx.beginPath();
        ctx.moveTo(s.x2, s.y2);
        ctx.lineTo(s.x2 - head * Math.cos(angle - Math.PI / 6), s.y2 - head * Math.sin(angle - Math.PI / 6));
        ctx.lineTo(s.x2 - head * Math.cos(angle + Math.PI / 6), s.y2 - head * Math.sin(angle + Math.PI / 6));
        ctx.closePath();
        ctx.fill();
        break;
      }
      case 'freehand':
        if (s.points && s.points.length > 1) {
          ctx.beginPath();
          ctx.moveTo(s.points[0].x, s.points[0].y);
          for (let i = 1; i < s.points.length; i++) {
            ctx.lineTo(s.points[i].x, s.points[i].y);
          }
          ctx.stroke();
        }
        break;
      case 'highlight':
        ctx.globalAlpha = 0.34;
        ctx.fillRect(rx, ry, rw, rh);
        break;
      case 'blur':
        if (rw >= 4 && rh >= 4) {
          const off = document.createElement('canvas');
          off.width = rw;
          off.height = rh;
          const octx = off.getContext('2d');
          if (octx) {
            octx.filter = `blur(${s.intensity ?? 10}px)`;
            octx.drawImage(canvas, rx, ry, rw, rh, 0, 0, rw, rh);
            ctx.drawImage(off, rx, ry);
          }
        }
        break;
      case 'pixelate':
        if (rw >= 4 && rh >= 4) {
          const block = Math.max(4, s.intensity ?? 12);
          const sw = Math.max(1, Math.floor(rw / block));
          const sh = Math.max(1, Math.floor(rh / block));
          const off = document.createElement('canvas');
          off.width = sw;
          off.height = sh;
          const octx = off.getContext('2d');
          if (octx) {
            octx.imageSmoothingEnabled = false;
            octx.drawImage(canvas, rx, ry, rw, rh, 0, 0, sw, sh);
            ctx.imageSmoothingEnabled = false;
            ctx.drawImage(off, 0, 0, sw, sh, rx, ry, rw, rh);
          }
        }
        break;
      case 'step': {
        const radius = Math.max(14, s.strokeWidth * 3.5);
        ctx.beginPath();
        ctx.arc(s.x1, s.y1, radius, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = '#ffffff';
        ctx.font = `700 ${Math.round(radius * 1.1)}px "Segoe UI", sans-serif`;
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(String(s.stepNumber ?? 1), s.x1, s.y1 + 1);
        break;
      }
      case 'text':
        if (s.text) {
          const fontSize = Math.max(16, s.strokeWidth * 5);
          ctx.font = `600 ${fontSize}px "Segoe UI", sans-serif`;
          ctx.textBaseline = 'top';
          ctx.shadowColor = 'rgba(0,0,0,0.45)';
          ctx.shadowBlur = 4;
          ctx.fillText(s.text, s.x1, s.y1);
        }
        break;
    }
    ctx.restore();
  };

  const commitShapes = (next: Shape[]) => {
    setUndoStack((prev) => [...prev, shapes]);
    setRedoStack([]);
    setShapes(next);
  };

  const handleUndo = () => {
    if (undoStack.length === 0) return;
    const prev = undoStack[undoStack.length - 1];
    setUndoStack(undoStack.slice(0, -1));
    setRedoStack((r) => [...r, shapes]);
    setShapes(prev);
  };

  const handleRedo = () => {
    if (redoStack.length === 0) return;
    const next = redoStack[redoStack.length - 1];
    setRedoStack(redoStack.slice(0, -1));
    setUndoStack((u) => [...u, shapes]);
    setShapes(next);
  };

  const toCanvasPoint = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current!;
    const rect = canvas.getBoundingClientRect();
    return {
      x: Math.round(((e.clientX - rect.left) / Math.max(1, rect.width)) * canvas.width),
      y: Math.round(((e.clientY - rect.top) / Math.max(1, rect.height)) * canvas.height),
    };
  };

  const onMouseDown = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!canvasRef.current || tool === 'select') return;
    const pt = toCanvasPoint(e);

    if (tool === 'crop') {
      setCropDragStart(pt);
      setCropRect({ x: pt.x, y: pt.y, w: 0, h: 0 });
      return;
    }
    if (tool === 'step') {
      commitShapes([
        ...shapes,
        {
          id: `${Date.now()}`,
          tool: 'step',
          x1: pt.x,
          y1: pt.y,
          x2: pt.x,
          y2: pt.y,
          color,
          strokeWidth,
          stepNumber: stepCounter,
        },
      ]);
      setStepCounter((c) => c + 1);
      return;
    }
    if (tool === 'text') {
      setTextDraft({ x: pt.x, y: pt.y, value: '' });
      return;
    }

    setDraft({
      id: `${Date.now()}`,
      tool,
      x1: pt.x,
      y1: pt.y,
      x2: pt.x,
      y2: pt.y,
      color,
      strokeWidth,
      points: tool === 'freehand' ? [pt] : undefined,
      intensity: blurRadius,
    });
  };

  const onMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!canvasRef.current) return;
    const pt = toCanvasPoint(e);

    if (tool === 'crop' && cropDragStart) {
      setCropRect({
        x: Math.min(cropDragStart.x, pt.x),
        y: Math.min(cropDragStart.y, pt.y),
        w: Math.abs(pt.x - cropDragStart.x),
        h: Math.abs(pt.y - cropDragStart.y),
      });
      return;
    }

    if (!draft) return;
    if (draft.tool === 'freehand') {
      setDraft({ ...draft, points: [...(draft.points ?? []), pt], x2: pt.x, y2: pt.y });
    } else {
      setDraft({ ...draft, x2: pt.x, y2: pt.y });
    }
  };

  const onMouseUp = () => {
    if (tool === 'crop' && cropDragStart) {
      setCropDragStart(null);
      return;
    }
    if (!draft) return;
    const dist = Math.hypot(draft.x2 - draft.x1, draft.y2 - draft.y1);
    if (dist >= 3 || (draft.points && draft.points.length > 2)) {
      commitShapes([...shapes, draft]);
    }
    setDraft(null);
  };

  const bakeCurrentCanvasToBase = (w: number, h: number, sx = 0, sy = 0, sw = imgSize.w, sh = imgSize.h) => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const off = document.createElement('canvas');
    off.width = w;
    off.height = h;
    const octx = off.getContext('2d');
    if (!octx) return;
    octx.drawImage(canvas, sx, sy, sw, sh, 0, 0, w, h);
    const dataUrl = off.toDataURL('image/png');
    const nextImg = new Image();
    nextImg.onload = () => {
      baseImageRef.current = nextImg;
      setImgSize({ w, h });
      setResizeW(w);
      setResizeH(h);
      setShapes([]);
      setUndoStack([]);
      setRedoStack([]);
      setCropRect(null);
    };
    nextImg.src = dataUrl;
  };

  const handleApplyCrop = () => {
    if (!cropRect || cropRect.w < 4 || cropRect.h < 4) return;
    const r = { ...cropRect };
    setCropRect(null);
    // Redraw without crop box overlay first
    const canvas = canvasRef.current;
    const baseImg = baseImageRef.current;
    if (!canvas || !baseImg) return;
    const ctx = canvas.getContext('2d')!;
    ctx.clearRect(0, 0, imgSize.w, imgSize.h);
    ctx.drawImage(baseImg, 0, 0, imgSize.w, imgSize.h);
    for (const s of shapes) renderShape(ctx, s, canvas);
    bakeCurrentCanvasToBase(r.w, r.h, r.x, r.y, r.w, r.h);
    onNotify(`Cropped to ${r.w}×${r.h}`);
  };

  const handleApplyResize = () => {
    if (resizeW < 4 || resizeH < 4) return;
    bakeCurrentCanvasToBase(resizeW, resizeH);
    setResizeOpen(false);
    onNotify(`Resized to ${resizeW}×${resizeH}`);
  };

  const handleSave = async (copyAlso: boolean) => {
    if (!canvasRef.current || !item?.file_path) return;
    const savedCrop = cropRect;
    setCropRect(null);
    drawCanvas();
    const dataUrl = canvasRef.current.toDataURL('image/png');
    setCropRect(savedCrop);
    try {
      await api.saveEditedCanvasPng(item.file_path, dataUrl, copyAlso);
      onSaved();
      onNotify(copyAlso ? 'Saved & copied to clipboard' : 'Saved changes');
    } catch (e) {
      onNotify(`Save failed: ${String(e)}`);
    }
  };

  if (!item || !item.file_path) {
    return (
      <div className="h-full flex items-center justify-center text-xs text-[var(--text-secondary)]">
        Select an image from Capture Studio or History to open it in the Annotation Editor.
      </div>
    );
  }

  const tools: Array<{ id: Tool; label: string; icon: React.ReactNode }> = [
    { id: 'select', label: 'Pan/View', icon: <MousePointer className="w-4 h-4" /> },
    { id: 'arrow', label: 'Arrow', icon: <ArrowUpRight className="w-4 h-4" /> },
    { id: 'rect', label: 'Rectangle', icon: <Square className="w-4 h-4" /> },
    { id: 'ellipse', label: 'Ellipse', icon: <Circle className="w-4 h-4" /> },
    { id: 'line', label: 'Line', icon: <Minus className="w-4 h-4" /> },
    { id: 'freehand', label: 'Pen', icon: <Pen className="w-4 h-4" /> },
    { id: 'text', label: 'Text', icon: <Type className="w-4 h-4" /> },
    { id: 'step', label: 'Step #', icon: <span className="text-[11px] font-bold">1</span> },
    { id: 'highlight', label: 'Highlight', icon: <Highlighter className="w-4 h-4" /> },
    { id: 'blur', label: 'Blur Redact', icon: <Droplets className="w-4 h-4" /> },
    { id: 'pixelate', label: 'Pixelate', icon: <Grid3x3 className="w-4 h-4" /> },
    { id: 'crop', label: 'Crop', icon: <Crop className="w-4 h-4" /> },
  ];

  return (
    <div className="h-full flex flex-col overflow-hidden">
      {/* Top Property Bar */}
      <div className="px-4 py-2.5 border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <div className="flex items-center gap-1">
            {SWATCHES.map((c) => (
              <button
                key={c}
                onClick={() => setColor(c)}
                aria-label={`Color ${c}`}
                className={`w-5 h-5 rounded-full border cursor-pointer ${
                  color === c ? 'ring-2 ring-[var(--accent)] ring-offset-1 ring-offset-[var(--bg-surface)]' : 'border-white/20'
                }`}
                style={{ backgroundColor: c }}
              />
            ))}
            <input
              type="color"
              value={color}
              onChange={(e) => setColor(e.target.value)}
              className="w-6 h-6 rounded cursor-pointer bg-transparent border-0"
              title="Custom color"
            />
          </div>

          <div className="h-5 w-px bg-[var(--border-subtle)]" />

          <label className="flex items-center gap-2 text-xs text-[var(--text-secondary)]">
            <span>Stroke</span>
            <input
              type="range"
              min={1}
              max={16}
              value={strokeWidth}
              onChange={(e) => setStrokeWidth(Number(e.target.value))}
              className="w-20 accent-[var(--accent)]"
            />
            <span className="font-mono-num w-5">{strokeWidth}</span>
          </label>

          {(tool === 'blur' || tool === 'pixelate') && (
            <label className="flex items-center gap-2 text-xs text-[var(--text-secondary)]">
              <span>{tool === 'blur' ? 'Blur' : 'Block'}</span>
              <input
                type="range"
                min={4}
                max={36}
                value={blurRadius}
                onChange={(e) => setBlurRadius(Number(e.target.value))}
                className="w-20 accent-[var(--accent)]"
              />
              <span className="font-mono-num w-5">{blurRadius}</span>
            </label>
          )}
        </div>

        <div className="flex items-center gap-2">
          {cropRect && cropRect.w >= 4 && (
            <button
              onClick={handleApplyCrop}
              className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[var(--accent)] text-white text-xs font-medium cursor-pointer"
            >
              <Check className="w-3.5 h-3.5" />
              Apply Crop ({cropRect.w}×{cropRect.h})
            </button>
          )}
          <button
            onClick={() => setResizeOpen(true)}
            className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs cursor-pointer"
          >
            <Maximize2 className="w-3.5 h-3.5" />
            Resize
          </button>
          <button
            onClick={handleUndo}
            disabled={undoStack.length === 0}
            title="Undo (Ctrl+Z)"
            className="p-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] disabled:opacity-40 cursor-pointer"
          >
            <Undo2 className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={handleRedo}
            disabled={redoStack.length === 0}
            title="Redo (Ctrl+Y)"
            className="p-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] disabled:opacity-40 cursor-pointer"
          >
            <Redo2 className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={() => shapes.length > 0 && commitShapes([])}
            disabled={shapes.length === 0}
            title="Clear annotations"
            className="p-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] disabled:opacity-40 cursor-pointer"
          >
            <Trash2 className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={() => handleSave(true)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)] hover:border-[var(--accent)] text-xs font-medium cursor-pointer"
          >
            <Clipboard className="w-3.5 h-3.5" />
            Save & Copy
          </button>
          <button
            onClick={() => handleSave(false)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-white text-xs font-medium cursor-pointer"
          >
            <Save className="w-3.5 h-3.5" />
            Save
          </button>
        </div>
      </div>

      {/* Main Workspace: Left Tool Rail + Canvas */}
      <div className="flex-1 flex overflow-hidden">
        <div className="w-14 border-r border-[var(--border-subtle)] bg-[var(--bg-surface)] py-3 flex flex-col items-center gap-1.5 overflow-y-auto shrink-0">
          {tools.map((t) => (
            <button
              key={t.id}
              onClick={() => setTool(t.id)}
              title={t.label}
              className={`w-10 h-10 rounded-lg flex items-center justify-center transition cursor-pointer ${
                tool === t.id
                  ? 'bg-[var(--accent)] text-white'
                  : 'text-[var(--text-secondary)] hover:bg-[var(--bg-elevated)]'
              }`}
            >
              {t.icon}
            </button>
          ))}
        </div>

        <div className="flex-1 overflow-auto bg-[var(--bg-canvas)] p-6 flex items-center justify-center relative">
          <div className="relative inline-block shadow-2xl border border-[var(--border-subtle)]">
            <canvas
              ref={canvasRef}
              onMouseDown={onMouseDown}
              onMouseMove={onMouseMove}
              onMouseUp={onMouseUp}
              style={{
                maxWidth: zoom === 1 ? '100%' : 'none',
                maxHeight: zoom === 1 ? 'calc(100vh - 170px)' : 'none',
                width: zoom === 1 ? 'auto' : `${imgSize.w * zoom}px`,
                height: zoom === 1 ? 'auto' : `${imgSize.h * zoom}px`,
              }}
              className={tool === 'select' ? 'cursor-default block' : 'cursor-crosshair block'}
            />

            {textDraft && (
              <div className="absolute top-4 left-4 p-2 rounded-lg bg-[var(--bg-surface)] border border-[var(--accent)] shadow-lg flex items-center gap-2">
                <input
                  autoFocus
                  value={textDraft.value}
                  onChange={(e) => setTextDraft({ ...textDraft, value: e.target.value })}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' && textDraft.value.trim()) {
                      commitShapes([
                        ...shapes,
                        {
                          id: `${Date.now()}`,
                          tool: 'text',
                          x1: textDraft.x,
                          y1: textDraft.y,
                          x2: textDraft.x,
                          y2: textDraft.y,
                          color,
                          strokeWidth,
                          text: textDraft.value,
                        },
                      ]);
                      setTextDraft(null);
                    } else if (e.key === 'Escape') {
                      setTextDraft(null);
                    }
                  }}
                  placeholder="Type annotation text & press Enter..."
                  className="px-2 py-1 rounded bg-[var(--bg-elevated)] text-xs w-60 focus:outline-none"
                />
                <button
                  onClick={() => setTextDraft(null)}
                  className="text-xs text-[var(--text-muted)] px-1.5 cursor-pointer"
                >
                  Cancel
                </button>
              </div>
            )}
          </div>

          {/* Bottom-right Zoom & Dimensions Pill */}
          <div className="fixed bottom-4 right-6 px-3 py-1 rounded-full bg-[var(--bg-surface)]/95 border border-[var(--border-subtle)] text-[11px] font-mono-num flex items-center gap-2 shadow">
            <span>
              {imgSize.w} × {imgSize.h}
            </span>
            <span className="text-[var(--text-muted)]">|</span>
            <button onClick={() => setZoom((z) => Math.max(0.25, z - 0.25))} className="cursor-pointer">
              -
            </button>
            <button onClick={() => setZoom(1)} className="cursor-pointer">
              {zoom === 1 ? 'Fit' : `${Math.round(zoom * 100)}%`}
            </button>
            <button onClick={() => setZoom((z) => Math.min(3, z + 0.25))} className="cursor-pointer">
              +
            </button>
          </div>
        </div>
      </div>

      {/* Resize Modal */}
      {resizeOpen && (
        <div className="fixed inset-0 bg-black/50 flex items-center justify-center z-50">
          <div className="w-80 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-strong)] p-4 space-y-3 shadow-2xl">
            <div className="text-sm font-semibold">Resize Image</div>
            <div className="grid grid-cols-2 gap-2">
              <label className="text-xs space-y-1">
                <span className="text-[var(--text-secondary)]">Width (px)</span>
                <input
                  type="number"
                  value={resizeW}
                  onChange={(e) => {
                    const w = Math.max(1, Number(e.target.value));
                    setResizeW(w);
                    if (keepAspect && imgSize.w > 0) {
                      setResizeH(Math.max(1, Math.round((w * imgSize.h) / imgSize.w)));
                    }
                  }}
                  className="w-full px-2.5 py-1.5 rounded bg-[var(--bg-elevated)] border border-[var(--border-subtle)] font-mono-num"
                />
              </label>
              <label className="text-xs space-y-1">
                <span className="text-[var(--text-secondary)]">Height (px)</span>
                <input
                  type="number"
                  value={resizeH}
                  onChange={(e) => {
                    const h = Math.max(1, Number(e.target.value));
                    setResizeH(h);
                    if (keepAspect && imgSize.h > 0) {
                      setResizeW(Math.max(1, Math.round((h * imgSize.w) / imgSize.h)));
                    }
                  }}
                  className="w-full px-2.5 py-1.5 rounded bg-[var(--bg-elevated)] border border-[var(--border-subtle)] font-mono-num"
                />
              </label>
            </div>
            <label className="flex items-center gap-2 text-xs">
              <input
                type="checkbox"
                checked={keepAspect}
                onChange={(e) => setKeepAspect(e.target.checked)}
              />
              Preserve aspect ratio
            </label>
            <div className="flex justify-end gap-2 pt-2">
              <button
                onClick={() => setResizeOpen(false)}
                className="px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] text-xs cursor-pointer"
              >
                Cancel
              </button>
              <button
                onClick={handleApplyResize}
                className="px-3 py-1.5 rounded-lg bg-[var(--accent)] text-white text-xs font-medium cursor-pointer"
              >
                Apply
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
