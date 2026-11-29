import { describe, it, expect, beforeEach, afterEach, vi } from "vitest";
import { render, screen, fireEvent, act } from "@testing-library/react";
import { ToastOverlay } from "../components/ToastOverlay";
import { SaveDirPicker } from "../components/SaveDirPicker";
import { useAppStore, mockSaveDirHistory } from "../store";

describe("ToastOverlay auto-dismiss & SaveDirPicker history", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    mockSaveDirHistory.length = 0;
    useAppStore.setState({
      toasts: [],
      lastSaveDir: null,
      saveDirHistory: [],
    });
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("auto-dismisses completed toast after 5s, pauses on hover, and keeps failed toast", () => {
    useAppStore.setState({
      toasts: [
        {
          id: "t-done",
          downloadId: "dl-1",
          kind: "completed",
          fileName: "archive.zip",
          saveDir: "D:/Mods",
          totalBytes: 3372233,
          createdAt: Date.now(),
        },
        {
          id: "t-fail",
          downloadId: "dl-2",
          kind: "failed",
          fileName: "broken.iso",
          saveDir: "D:/Mods",
          errorMessage: "HTTP 404",
          createdAt: Date.now(),
        },
      ],
    });

    render(<ToastOverlay />);
    expect(screen.getByText("archive.zip")).toBeDefined();
    expect(screen.getByText("broken.iso")).toBeDefined();

    // Hovering completed toast pauses its auto-dismiss timer
    const doneTitle = screen.getByText("archive.zip");
    fireEvent.mouseEnter(doneTitle.closest("div.pointer-events-auto")!);
    act(() => {
      vi.advanceTimersByTime(6000);
    });
    expect(screen.getByText("archive.zip")).toBeDefined();

    // Moving cursor away resumes auto-dismiss after 5s; failed toast remains
    fireEvent.mouseLeave(doneTitle.closest("div.pointer-events-auto")!);
    act(() => {
      vi.advanceTimersByTime(5100);
    });
    expect(screen.queryByText("archive.zip")).toBeNull();
    expect(screen.getByText("broken.iso")).toBeDefined();
  });

  it("remembers save directories, shows history dropdown, selects, and deletes entries", async () => {
    await useAppStore.getState().rememberSaveDir("D:/Mods/GameA");
    await useAppStore.getState().rememberSaveDir("D:/Games/Archive");

    let current = "D:/Games/Archive";
    const onChange = (next: string) => {
      current = next;
    };

    const { rerender } = render(<SaveDirPicker value={current} onChange={onChange} />);

    // Open history dropdown
    await act(async () => {
      fireEvent.click(screen.getByLabelText("Riwayat Lokasi Folder"));
    });

    expect(screen.getByText("D:/Mods/GameA")).toBeDefined();
    expect(screen.getByText("D:/Games/Archive")).toBeDefined();

    // Select an earlier folder from history
    await act(async () => {
      fireEvent.click(screen.getByText("D:/Mods/GameA"));
    });
    expect(current).toBe("D:/Mods/GameA");

    rerender(<SaveDirPicker value={current} onChange={onChange} />);

    // Open again and remove D:/Games/Archive from history
    await act(async () => {
      fireEvent.click(screen.getByLabelText("Riwayat Lokasi Folder"));
    });
    await act(async () => {
      fireEvent.click(screen.getByLabelText("Hapus D:/Games/Archive dari riwayat"));
    });
    expect(screen.queryByText("D:/Games/Archive")).toBeNull();
    expect(useAppStore.getState().saveDirHistory).toEqual(["D:/Mods/GameA"]);
  });
});
