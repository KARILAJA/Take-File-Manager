import React, { useEffect, useRef, useState } from "react";
import { Check, Folder, History, RotateCcw, X } from "lucide-react";
import { useAppStore } from "../store";

interface SaveDirPickerProps {
  value: string;
  onChange: (dir: string) => void;
  placeholder?: string;
}

/**
 * Folder input with native Explorer browse + persistent recent location history dropdown.
 */
export const SaveDirPicker: React.FC<SaveDirPickerProps> = ({
  value,
  onChange,
  placeholder = "C:\\Users\\...\\Downloads",
}) => {
  const {
    saveDirHistory,
    loadSaveDirHistory,
    rememberSaveDir,
    removeSaveDirFromHistory,
    getOsDefaultDownloadDir,
    pickFolder,
  } = useAppStore();

  const [open, setOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    loadSaveDirHistory();
  }, [loadSaveDirHistory]);

  useEffect(() => {
    if (!open) return;
    const onMouseDown = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", onMouseDown);
    return () => document.removeEventListener("mousedown", onMouseDown);
  }, [open]);

  const handleBrowse = async () => {
    const chosen = await pickFolder(value || undefined);
    if (chosen) {
      onChange(chosen);
      await rememberSaveDir(chosen);
    }
  };

  const handleSelectHistory = async (dir: string) => {
    onChange(dir);
    setOpen(false);
    await rememberSaveDir(dir);
  };

  const handleUseDefault = async () => {
    const osDir = await getOsDefaultDownloadDir();
    onChange(osDir);
    setOpen(false);
  };

  return (
    <div ref={containerRef} className="relative">
      <div className="flex gap-1.5">
        <input
          type="text"
          value={value}
          onChange={(e) => onChange(e.target.value)}
          placeholder={placeholder}
          className="flex-1 min-w-0 rounded-lg border border-tg-outline/40 bg-tg-lowest px-2.5 py-1.5 text-xs text-tg-ink font-mono focus:border-tg-primary focus:outline-none"
        />
        <button
          type="button"
          onClick={() => setOpen((v) => !v)}
          title="Riwayat Lokasi Folder Simpan"
          aria-label="Riwayat Lokasi Folder"
          className={`flex items-center gap-1 rounded-lg border px-2 py-1.5 text-[11px] transition ${
            open
              ? "border-tg-primary bg-tg-primary-container/20 text-tg-primary"
              : "border-tg-outline/40 bg-tg-high text-tg-ink hover:bg-tg-highest"
          }`}
        >
          <History className="h-3.5 w-3.5 text-tg-secondary" />
          {saveDirHistory.length > 0 && (
            <span className="font-mono text-[10px] text-tg-muted">
              {saveDirHistory.length}
            </span>
          )}
        </button>
        <button
          type="button"
          onClick={handleBrowse}
          title="Pilih Folder Simpan"
          aria-label="Pilih Folder Simpan"
          className="rounded-lg border border-tg-outline/40 bg-tg-high px-2.5 py-1.5 text-tg-ink hover:bg-tg-highest"
        >
          <Folder className="h-4 w-4 text-tg-tertiary" />
        </button>
      </div>

      {open && (
        <div className="absolute left-0 right-0 z-50 mt-1 rounded-lg border border-tg-outline/50 bg-tg-card shadow-2xl overflow-hidden text-xs">
          <div className="flex items-center justify-between border-b border-tg-outline/30 bg-tg-low px-2.5 py-1.5">
            <span className="text-[11px] font-semibold text-tg-ink">
              Riwayat Lokasi Folder
            </span>
            <button
              type="button"
              onClick={handleUseDefault}
              className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] text-tg-primary hover:bg-tg-high"
            >
              <RotateCcw className="h-2.5 w-2.5" />
              Folder Bawaan
            </button>
          </div>

          <div className="max-h-44 overflow-y-auto py-1">
            {saveDirHistory.length === 0 ? (
              <div className="px-3 py-2 text-[11px] text-tg-muted">
                Belum ada riwayat lokasi. Pilih folder saat mengunduh untuk menyimpannya di sini.
              </div>
            ) : (
              saveDirHistory.map((dir) => {
                const isSelected =
                  value.trim().replace(/[\\/]+$/, "").toLowerCase() ===
                  dir.trim().replace(/[\\/]+$/, "").toLowerCase();
                return (
                  <div
                    key={dir}
                    className={`flex items-center justify-between gap-1 px-2.5 py-1.5 hover:bg-tg-high ${
                      isSelected ? "bg-tg-primary-container/15" : ""
                    }`}
                  >
                    <button
                      type="button"
                      onClick={() => handleSelectHistory(dir)}
                      title={dir}
                      className="flex flex-1 min-w-0 items-center gap-1.5 text-left"
                    >
                      <Check
                        className={`h-3 w-3 flex-shrink-0 ${
                          isSelected ? "text-tg-secondary opacity-100" : "opacity-0"
                        }`}
                      />
                      <span className="truncate font-mono text-[11px] text-tg-ink">{dir}</span>
                    </button>
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        removeSaveDirFromHistory(dir);
                      }}
                      title="Hapus dari riwayat"
                      aria-label={`Hapus ${dir} dari riwayat`}
                      className="rounded p-0.5 text-tg-muted hover:bg-tg-highest hover:text-tg-error"
                    >
                      <X className="h-3 w-3" />
                    </button>
                  </div>
                );
              })
            )}
          </div>
        </div>
      )}
    </div>
  );
};
