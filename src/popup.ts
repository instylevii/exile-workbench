import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { reportCard, type Report } from "./report";

const root = document.getElementById("report")!;

// The window is hidden until place_popup gives it this size and a position.
getCurrentWebviewWindow().listen<Report>("report", ({ payload }) => {
  root.replaceChildren(reportCard(payload));
  const { width, height } = root.getBoundingClientRect();
  void invoke("place_popup", { width, height });
});
