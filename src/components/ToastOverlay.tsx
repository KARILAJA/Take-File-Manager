import React, { useEffect, useState } from "react";
import { CheckCircle2, AlertTriangle, FolderOpen, FileText, RotateCcw, X } from "lucide-react";
import { DownloadToast, useAppStore } from "../store";
import { formatBytes, joinPath } from "../utils/format";

const COMPLETED_TOAST_TIMEOUT_MS = 5000;

interface ToastCardProps {
  toast: DownloadToast;
  onDismiss: (id: string) => void;
  onOpenFile: (path: string) => void;
  onOpenFolder: (path: string) => void;
  onResume: (downloadId: string) => void;
}

const ToastCard: React.FC<ToastCardProps> = ({
  toast,
  onDismiss,
  onOpenFile,
  onOpenFolder,
  onResume,
}) => {
  const [hovered, setHovered] = useState(false);
  const isCompleted = toast.kind === "completed";
  const fullPath = joinPath(toast.saveDir, toast.fileName);

  useEffect(() => {
    if (!isCompleted || hovered) return;
    const timer = setTimeout(() => {
      onDismiss(toast.id);
    }, COMPLETED_TOAST_TIMEOUT_MS);
    return () => clearTimeout(timer);
  }, [isCompleted, hovered, toast.id, onDismiss]);

  return (
    <div
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      className={`pointer-events-auto rounded-xl border bg-tg-card/95 backdrop-blur-md p-3 shadow-2xl text-xs transition-all ${
        isCompleted ? "border-tg-secondary/50" : "border-tg-error/50"
      }`}
    >
      <div className="flex items-start justify-between gap-2">
        <div className="flex items-center gap-2">
          {isCompleted ? (
            <CheckCircle2 className="h-4 w-4 text-tg-secondary flex-shrink-0" />
          ) : (
            <AlertTriangle className="h-4 w-4 text-tg-error flex-shrink-0" />
          )}
          <span className={`font-semibold ${isCompleted ? "text-tg-secondary" : "text-tg-error"}`}>
            {isCompleted ? "Unduhan Selesai" : "Unduhan Terputus / Gagal"}
          </span>
        </div>
        <button
          onClick={() => onDismiss(toast.id)}
          aria-label="Tutup pemberitahuan"
          className="rounded p-0.5 text-tg-muted hover:bg-tg-high hover:text-tg-ink"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>

      <div className="mt-1.5 font-medium text-tg-ink truncate" title={toast.fileName}>
        {toast.fileName}
      </div>
      {toast.totalBytes !== undefined && isCompleted && (
        <div className="text-[10px] font-mono text-tg-muted mt-0.5">
          {formatBytes(toast.totalBytes)}
        </div>
      )}
      {toast.errorMessage && !isCompleted && (
        <div className="text-[10px] font-mono text-tg-error/90 mt-0.5 line-clamp-2">
          {toast.errorMessage}
        </div>
      )}

      <div className="mt-2.5 flex items-center gap-1.5">
        {isCompleted ? (
          <>
            <button
              onClick={() => {
                onOpenFile(fullPath);
                onDismiss(toast.id);
              }}
              className="flex items-center gap-1 rounded-md bg-tg-secondary px-2.5 py-1 text-[11px] font-semibold text-slate-950 hover:brightness-110"
            >
              <FileText className="h-3 w-3" /> Buka File
            </button>
            <button
              onClick={() => {
                onOpenFolder(fullPath);
                onDismiss(toast.id);
              }}
              className="flex items-center gap-1 rounded-md border border-tg-outline/40 bg-tg-high px-2.5 py-1 text-[11px] text-tg-ink hover:bg-tg-highest"
            >
              <FolderOpen className="h-3 w-3 text-tg-tertiary" /> Folder
            </button>
          </>
        ) : (
          <button
            onClick={() => {
              onResume(toast.downloadId);
              onDismiss(toast.id);
            }}
            className="flex items-center gap-1 rounded-md bg-tg-primary-container px-2.5 py-1 text-[11px] font-semibold text-white hover:brightness-110"
          >
            <RotateCcw className="h-3 w-3" /> Coba Lagi
          </button>
        )}
      </div>
    </div>
  );
};

export const ToastOverlay: React.FC = () => {
  const { toasts, dismissToast, openFile, openFolder, resumeDownload } = useAppStore();

  if (toasts.length === 0) return null;

  return (
    <div className="fixed bottom-10 right-4 z-40 flex flex-col gap-2 w-80 pointer-events-none">
      {toasts.map((toast) => (
        <ToastCard
          key={toast.id}
          toast={toast}
          onDismiss={dismissToast}
          onOpenFile={openFile}
          onOpenFolder={openFolder}
          onResume={resumeDownload}
        />
      ))}
    </div>
  );
};
