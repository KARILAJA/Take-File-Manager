import { describe, it, expect, beforeEach } from "vitest";
import { render, screen, fireEvent, act } from "@testing-library/react";
import App from "../App";
import { useAppStore, mockDownloads } from "../store";

describe("Missing file detection & Missing filter list", () => {
  beforeEach(() => {
    mockDownloads.length = 0;
    useAppStore.setState({
      downloads: [],
      filter: "all",
      activeView: "downloads",
      selectedId: null,
      selectedIds: [],
      isAddModalOpen: false,
      isDetailModalOpen: false,
      completedModalItem: null,
    });
  });

  it("separates missing completed files from completed list and triggers re-download", async () => {
    mockDownloads.push(
      {
        id: "dl-ok",
        url: "https://example.com/ok.zip",
        file_name: "ok.zip",
        save_dir: "D:/Downloads",
        total_bytes: 1024,
        downloaded: 1024,
        status: "completed",
        resumable: true,
        category: "compressed",
        progress_percent: 100,
        speed_bps: 0,
        created_at: Date.now(),
        file_missing: false,
      },
      {
        id: "dl-gone",
        url: "https://example.com/moved_or_deleted.zip",
        file_name: "moved_or_deleted.zip",
        save_dir: "D:/Downloads",
        total_bytes: 2048,
        downloaded: 2048,
        status: "completed",
        resumable: true,
        category: "compressed",
        progress_percent: 100,
        speed_bps: 0,
        created_at: Date.now() - 1000,
        file_missing: true,
      }
    );

    await act(async () => {
      render(<App />);
    });

    // Completed view shows only ok.zip
    await act(async () => {
      useAppStore.getState().setFilter("completed");
    });
    expect(screen.getByText("ok.zip")).toBeDefined();
    expect(screen.queryByText("moved_or_deleted.zip")).toBeNull();

    // Missing view shows only moved_or_deleted.zip with Unduh Ulang button
    await act(async () => {
      useAppStore.getState().setFilter("missing");
    });
    expect(screen.getByText("moved_or_deleted.zip")).toBeDefined();
    expect(screen.queryByText("ok.zip")).toBeNull();

    await act(async () => {
      fireEvent.click(screen.getByTitle("Unduh Ulang"));
    });
    expect(mockDownloads.find((d) => d.id === "dl-gone")?.status).toBe("downloading");
  });
});
