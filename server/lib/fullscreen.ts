// Double-click a video or a shared screen: full screen, and double-click again to leave.
// Safari's webkit names too; a refusal (e.g. an app that doesn't allow it) is ignored.
export function toggleFullscreen(e: { currentTarget: EventTarget; stopPropagation(): void }) {
  e.stopPropagation();                                  // one request only (not the video and its box too)
  const d = document as Document & { webkitFullscreenElement?: Element; webkitExitFullscreen?: () => void };
  if (d.fullscreenElement || d.webkitFullscreenElement) {
    if (d.exitFullscreen) void d.exitFullscreen().catch(() => {}); else d.webkitExitFullscreen?.();
    return;
  }
  const el = e.currentTarget as HTMLElement & { webkitRequestFullscreen?: () => void };
  if (el.requestFullscreen) void el.requestFullscreen().catch(() => {}); else el.webkitRequestFullscreen?.();
}
